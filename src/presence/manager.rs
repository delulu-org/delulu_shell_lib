use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::payload::{
    build_activity, signature, PresenceMedia, PresenceSnapshot, PresenceStatus, PUSH_INTERVAL_MS,
    RETRY_INTERVAL_MS, SEEK_TOLERANCE_MS,
};
use super::transport::{connect_default, DiscordTransport};

#[derive(Clone)]
struct SnapshotState {
    enabled: bool,
    has_media: bool,
    snapshot: PresenceSnapshot,
    dirty: bool,
}

impl Default for SnapshotState {
    fn default() -> Self {
        Self {
            enabled: true,
            has_media: false,
            snapshot: PresenceSnapshot::default(),
            dirty: false,
        }
    }
}

#[derive(Default)]
struct TransportState {
    transport: Option<Box<dyn DiscordTransport>>,
    last_key: String,
    last_push: Option<Instant>,
    last_attempt: Option<Instant>,
    last_end_ms: i64,
    nonce_seq: u64,
}

/// Manages Discord Rich Presence lifecycle without blocking playback event threads.
pub struct DiscordPresenceManager {
    shared: Arc<(Mutex<SnapshotState>, Condvar)>,
    connected: Arc<AtomicBool>,
}

impl Default for DiscordPresenceManager {
    fn default() -> Self {
        Self::new()
    }
}

impl DiscordPresenceManager {
    pub fn new() -> Self {
        let shared = Arc::new((Mutex::new(SnapshotState::default()), Condvar::new()));
        let connected = Arc::new(AtomicBool::new(false));
        let worker_shared = Arc::clone(&shared);
        let worker_connected = Arc::clone(&connected);
        // Named-pipe connect/read on Windows can block; keep all I/O off the MPV event thread.
        let _ = std::thread::Builder::new()
            .name("discord-presence".to_string())
            .spawn(move || Self::worker_loop(worker_shared, worker_connected));
        Self { shared, connected }
    }

    pub fn status(&self) -> PresenceStatus {
        let connected = self.connected.load(Ordering::Relaxed);
        let (enabled, has_media, playing) = self
            .shared
            .0
            .lock()
            .map(|g| {
                (
                    g.enabled,
                    g.has_media,
                    g.snapshot.is_playing_for_presence(),
                )
            })
            .unwrap_or((false, false, false));
        PresenceStatus {
            enabled,
            connected,
            has_media,
            playing,
            showing: enabled && connected && has_media && playing,
        }
    }

    fn update_snapshot<F: FnOnce(&mut SnapshotState)>(&self, f: F) {
        if let Ok(mut guard) = self.shared.0.lock() {
            f(&mut guard);
            guard.dirty = true;
            self.shared.1.notify_one();
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.update_snapshot(|s| s.enabled = enabled);
    }

    pub fn set_media(&self, media: PresenceMedia) {
        self.update_snapshot(|s| {
            s.has_media = !media.title.trim().is_empty();
            s.snapshot.media = media;
        });
    }

    pub fn on_playback_state(&self, is_playing: bool, is_buffering: bool) {
        self.update_snapshot(|s| {
            s.snapshot.is_playing = is_playing;
            s.snapshot.is_buffering = is_buffering;
        });
    }

    pub fn on_playback_time(&self, position_secs: f64, duration_secs: f64) {
        self.update_snapshot(|s| {
            s.snapshot.position_secs = position_secs;
            if duration_secs > 0.0 {
                s.snapshot.duration_secs = duration_secs;
            }
        });
    }

    pub fn on_playback_ended(&self) {
        self.clear();
    }

    pub fn clear(&self) {
        self.update_snapshot(|s| {
            s.has_media = false;
            s.snapshot = PresenceSnapshot::default();
        });
    }

    pub fn tick_heartbeat(&self) {
        if let Ok(mut guard) = self.shared.0.lock() {
            if guard.has_media && guard.enabled && guard.snapshot.is_playing_for_presence() {
                guard.dirty = true;
                self.shared.1.notify_one();
            }
        }
    }

    fn worker_loop(
        shared: Arc<(Mutex<SnapshotState>, Condvar)>,
        connected: Arc<AtomicBool>,
    ) {
        let mut io = TransportState::default();
        let (lock, cvar) = &*shared;
        loop {
            let (snap, was_dirty) = {
                let mut guard = match lock.lock() {
                    Ok(g) => g,
                    Err(_) => return,
                };
                while !guard.dirty {
                    let should_poll =
                        guard.has_media && guard.enabled && guard.snapshot.is_playing_for_presence();
                    if should_poll {
                        // Wake periodically so Discord launched mid-playback or restarted is picked up.
                        let (next_guard, wait_res) = match cvar.wait_timeout(
                            guard,
                            Duration::from_millis(RETRY_INTERVAL_MS),
                        ) {
                            Ok(res) => res,
                            Err(_) => return,
                        };
                        guard = next_guard;
                        if wait_res.timed_out() {
                            break;
                        }
                    } else {
                        guard = match cvar.wait(guard) {
                            Ok(g) => g,
                            Err(_) => return,
                        };
                    }
                }
                let was_dirty = guard.dirty;
                guard.dirty = false;
                (guard.clone(), was_dirty)
            };
            if was_dirty {
                io.last_attempt = None;
            }
            Self::evaluate(&snap, &mut io);
            let is_open = io.transport.as_ref().is_some_and(|t| t.is_open());
            connected.store(is_open, Ordering::Relaxed);
        }
    }

    fn evaluate(state: &SnapshotState, io: &mut TransportState) {
        if !state.enabled || !state.has_media || state.snapshot.media.title.trim().is_empty() {
            Self::clear_and_disconnect(io);
            return;
        }

        let now = Instant::now();
        let now_epoch_ms = epoch_ms();
        let remaining_ms = ((state.snapshot.duration_secs - state.snapshot.position_secs).max(0.0)
            * 1000.0) as i64;
        let end_ms = now_epoch_ms as i64 + remaining_ms;
        let seeked = (end_ms - io.last_end_ms).abs() > SEEK_TOLERANCE_MS;
        let key = signature(&state.snapshot);

        let within_push_interval = io
            .last_push
            .is_some_and(|t| now.duration_since(t).as_millis() < PUSH_INTERVAL_MS as u128);

        if key == io.last_key && !seeked && within_push_interval {
            return;
        }

        if !Self::ensure_connected(io, now) {
            return;
        }

        io.nonce_seq += 1;
        let nonce = format!("delulu-{}", io.nonce_seq);
        let activity = build_activity(&state.snapshot, now_epoch_ms);
        let pid = std::process::id();

        let sent = io
            .transport
            .as_ref()
            .is_some_and(|t| t.set_activity(activity, pid, &nonce));

        if !sent {
            if let Some(t) = io.transport.take() {
                t.close();
            }
            io.last_attempt = Some(Instant::now());
            return;
        }

        io.last_key = key;
        io.last_push = Some(now);
        io.last_end_ms = end_ms;
    }

    fn ensure_connected(io: &mut TransportState, now: Instant) -> bool {
        if io.transport.as_ref().is_some_and(|t| t.is_open()) {
            return true;
        }
        if let Some(old) = io.transport.take() {
            old.close();
        }
        if io
            .last_attempt
            .is_some_and(|t| now.duration_since(t).as_millis() < RETRY_INTERVAL_MS as u128)
        {
            return false;
        }
        io.last_attempt = Some(now);
        io.transport = connect_default();
        io.transport.is_some()
    }

    fn clear_activity_only(io: &mut TransportState) {
        io.last_key.clear();
        io.last_push = None;
        io.last_end_ms = 0;
        if let Some(active) = io.transport.as_ref() {
            io.nonce_seq += 1;
            let nonce = format!("delulu-{}", io.nonce_seq);
            if !active.clear_activity(std::process::id(), &nonce) {
                if let Some(dead) = io.transport.take() {
                    dead.close();
                }
            }
        }
    }

    fn clear_and_disconnect(io: &mut TransportState) {
        Self::clear_activity_only(io);
        if let Some(active) = io.transport.take() {
            io.last_attempt = None;
            active.close();
        }
    }
}

fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_updates_do_not_block_caller() {
        let mgr = DiscordPresenceManager::new();
        mgr.set_media(PresenceMedia {
            title: "Severance".to_string(),
            ..Default::default()
        });
        let start = Instant::now();
        mgr.on_playback_state(true, false);
        mgr.on_playback_time(42.0, 3000.0);
        mgr.on_playback_state(false, true);
        assert!(start.elapsed().as_millis() < 50);
    }

    struct MockTransport {
        open: std::sync::atomic::AtomicBool,
        frames: Mutex<Vec<String>>,
    }

    impl DiscordTransport for MockTransport {
        fn is_open(&self) -> bool {
            self.open.load(std::sync::atomic::Ordering::Relaxed)
        }
        fn send_frame(&self, frame_json: &str) -> bool {
            self.frames.lock().unwrap().push(frame_json.to_string());
            true
        }
        fn close(&self) {
            self.open.store(false, std::sync::atomic::Ordering::Relaxed);
        }
    }

    #[test]
    fn pause_clears_without_closing_and_resume_re_sends_activity() {
        let frames_ref = Arc::new(Mutex::new(Vec::<String>::new()));
        struct SharedMock(Arc<Mutex<Vec<String>>>);
        impl DiscordTransport for SharedMock {
            fn is_open(&self) -> bool {
                true
            }
            fn send_frame(&self, frame_json: &str) -> bool {
                self.0.lock().unwrap().push(frame_json.to_string());
                true
            }
            fn close(&self) {}
        }

        let mut io = TransportState {
            transport: Some(Box::new(SharedMock(frames_ref.clone()))),
            ..Default::default()
        };
        let mut snap = SnapshotState {
            enabled: true,
            has_media: true,
            snapshot: PresenceSnapshot {
                media: PresenceMedia {
                    title: "Severance".to_string(),
                    ..Default::default()
                },
                is_playing: true,
                duration_secs: 3000.0,
                position_secs: 100.0,
                ..Default::default()
            },
            dirty: false,
        };

        DiscordPresenceManager::evaluate(&snap, &mut io);
        assert!(io.transport.is_some());
        assert_eq!(frames_ref.lock().unwrap().len(), 1);

        // Pause updates activity to paused (no timestamps) while keeping the open transport
        snap.snapshot.is_playing = false;
        DiscordPresenceManager::evaluate(&snap, &mut io);
        assert!(io.transport.is_some());
        assert_eq!(frames_ref.lock().unwrap().len(), 2);
        assert!(frames_ref.lock().unwrap()[1].contains("Delulu · Paused"));
        assert!(!frames_ref.lock().unwrap()[1].contains("\"timestamps\""));

        // Resume immediately re-pushes active playback with timestamps on the same transport
        snap.snapshot.is_playing = true;
        DiscordPresenceManager::evaluate(&snap, &mut io);
        assert_eq!(frames_ref.lock().unwrap().len(), 3);
        assert!(frames_ref.lock().unwrap()[2].contains("Severance"));
        assert!(frames_ref.lock().unwrap()[2].contains("\"timestamps\""));

        let _unused = MockTransport {
            open: std::sync::atomic::AtomicBool::new(true),
            frames: Mutex::new(Vec::new()),
        };
    }
}
