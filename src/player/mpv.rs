// ============================================================================
// Delulu Shell Lib - MPV Desktop Backend
// Hardware-accelerated Direct3D 11 video underlay with dynamic property observers
// ============================================================================

#![cfg(target_os = "windows")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread;
use libmpv2::{events::Event, Format, Mpv};

use crate::events::ShellEventSink;
use crate::presence::DiscordPresenceManager;
use super::traits::{
    AudioDevice, AudioTrackItem, Chapter, EmbeddedSubtitleTrack, PlaybackEndedPayload, PlaybackStatePayload, PlaybackTimePayload, PlayerConfig,
    PlayerEngine, StreamMetadataPayload, VideoReadyPayload, VideoTrackItem,
};

fn emit_payload(events: &dyn ShellEventSink, event: &str, payload: impl serde::Serialize) {
    if let Ok(val) = serde_json::to_value(payload) {
        events.emit(event, val);
    }
}

fn emit_time(
    events: &dyn ShellEventSink,
    presence: Option<&Arc<DiscordPresenceManager>>,
    position: f64,
    duration: f64,
    buffered: f64,
) {
    emit_payload(events, "player:time", PlaybackTimePayload { position, duration, buffered });
    if let Some(p) = presence {
        p.on_playback_time(position, duration);
    }
}

fn emit_state(
    events: &dyn ShellEventSink,
    presence: Option<&Arc<DiscordPresenceManager>>,
    is_playing: bool,
    is_buffering: bool,
    volume: f64,
) {
    emit_payload(events, "player:state", PlaybackStatePayload { is_playing, is_buffering, volume });
    if let Some(p) = presence {
        p.on_playback_state(is_playing, is_buffering);
    }
}

fn clear_presence(presence: Option<&Arc<DiscordPresenceManager>>) {
    if let Some(p) = presence {
        p.on_playback_ended();
    }
}

fn parse_resolution_from_title(title: &str) -> (Option<u32>, Option<u32>) {
    for token in title.split(|c: char| !c.is_ascii_alphanumeric() && c != 'x' && c != 'X') {
        if let Some((w_str, h_str)) = token.split_once('x').or_else(|| token.split_once('X')) {
            if let (Ok(w), Ok(h)) = (w_str.parse::<u32>(), h_str.parse::<u32>()) {
                if w >= 64 && h >= 64 {
                    return (Some(w), Some(h));
                }
            }
        }
    }
    (None, None)
}

fn extract_mpv_metadata(mpv: &Mpv) -> StreamMetadataPayload {
    let video_w = mpv
        .get_property::<i64>("dwidth")
        .or_else(|_| mpv.get_property::<i64>("video-params/w"))
        .or_else(|_| mpv.get_property::<i64>("video-out-params/w"))
        .or_else(|_| mpv.get_property::<i64>("width"))
        .unwrap_or(0) as u64;
    let video_h = mpv
        .get_property::<i64>("dheight")
        .or_else(|_| mpv.get_property::<i64>("video-params/h"))
        .or_else(|_| mpv.get_property::<i64>("video-out-params/h"))
        .or_else(|_| mpv.get_property::<i64>("height"))
        .unwrap_or(0) as u64;
    let video_codec = mpv
        .get_property::<String>("video-codec")
        .or_else(|_| mpv.get_property::<String>("video-format"))
        .unwrap_or_default();
    let audio_codec = mpv
        .get_property::<String>("audio-codec-name")
        .or_else(|_| mpv.get_property::<String>("audio-codec"))
        .unwrap_or_default();
    let audio_channels = mpv
        .get_property::<String>("audio-params/channels")
        .or_else(|_| mpv.get_property::<i64>("audio-params/channel-count").map(|v| v.to_string()))
        .or_else(|_| mpv.get_property::<i64>("audio-params/channels").map(|v| v.to_string()))
        .or_else(|_| mpv.get_property::<String>("audio-channels"))
        .unwrap_or_default();
    let pixel_format = mpv
        .get_property::<String>("video-params/pixelformat")
        .or_else(|_| mpv.get_property("video-format"))
        .unwrap_or_default();
    let color_gamma = mpv.get_property::<String>("video-params/gamma").unwrap_or_default();
    let color_primaries = mpv.get_property::<String>("video-params/primaries").unwrap_or_default();
    let color_matrix = mpv.get_property::<String>("video-params/colormatrix").unwrap_or_default();
    let fps = mpv
        .get_property::<f64>("container-fps")
        .or_else(|_| mpv.get_property("estimated-vf-fps"))
        .or_else(|_| mpv.get_property("fps"))
        .unwrap_or(0.0);

    // Chapters live in the container (MKV/MP4); streams usually have none.
    let chapter_count = mpv.get_property::<i64>("chapters").unwrap_or(0);
    let mut chapters = Vec::new();
    for i in 0..chapter_count.max(0) {
        let time = mpv
            .get_property::<f64>(&format!("chapter-list/{i}/time"))
            .unwrap_or(-1.0);
        if time < 0.0 {
            continue;
        }
        let title = mpv
            .get_property::<String>(&format!("chapter-list/{i}/title"))
            .unwrap_or_default();
        chapters.push(Chapter { title, time });
    }

    // Embedded subtitle tracks inside video container (MKV/MP4/TS)
    let track_count = mpv.get_property::<i64>("track-list/count").unwrap_or(0);
    let mut embedded_subtitles = Vec::new();
    let mut seen_tracks = std::collections::HashSet::new();
    for i in 0..track_count.max(0) {
        let track_type = mpv
            .get_property::<String>(&format!("track-list/{i}/type"))
            .unwrap_or_default();
        if track_type != "sub" {
            continue;
        }
        // Avoid listing external subtitles that were loaded dynamically via sub-add
        let external = mpv
            .get_property::<bool>(&format!("track-list/{i}/external"))
            .unwrap_or(false);
        if external {
            continue;
        }

        let id = mpv
            .get_property::<i64>(&format!("track-list/{i}/id"))
            .unwrap_or(i + 1);
        let title = mpv
            .get_property::<String>(&format!("track-list/{i}/title"))
            .unwrap_or_default();
        let lang = mpv
            .get_property::<String>(&format!("track-list/{i}/lang"))
            .unwrap_or_default();
        let codec = mpv
            .get_property::<String>(&format!("track-list/{i}/codec"))
            .unwrap_or_default();
        let is_default = mpv
            .get_property::<bool>(&format!("track-list/{i}/default"))
            .unwrap_or(false);
        let is_forced = mpv
            .get_property::<bool>(&format!("track-list/{i}/forced"))
            .unwrap_or(false);

        // Deduplicate embedded tracks by lang + title + codec
        let dedup_key = format!(
            "{}:{}:{}",
            lang.trim().to_lowercase(),
            title.trim().to_lowercase(),
            codec.trim().to_lowercase()
        );
        if !seen_tracks.insert(dedup_key) {
            continue;
        }

        embedded_subtitles.push(EmbeddedSubtitleTrack {
            id,
            title: if title.is_empty() {
                if !lang.is_empty() {
                    format!("Track {} ({})", id, lang)
                } else {
                    format!("Track {}", id)
                }
            } else {
                title
            },
            lang: if lang.is_empty() { "und".to_string() } else { lang },
            codec,
            is_default,
            is_forced,
        });
    }

    // Audio tracks inside video container (MKV/MP4/TS)
    let mut audio_tracks = Vec::new();
    let current_aid = mpv.get_property::<i64>("aid").ok();
    for i in 0..track_count.max(0) {
        let track_type = mpv
            .get_property::<String>(&format!("track-list/{i}/type"))
            .unwrap_or_default();
        if track_type != "audio" {
            continue;
        }

        let id = mpv
            .get_property::<i64>(&format!("track-list/{i}/id"))
            .unwrap_or(i + 1);
        let title = mpv
            .get_property::<String>(&format!("track-list/{i}/title"))
            .unwrap_or_default();
        let lang = mpv
            .get_property::<String>(&format!("track-list/{i}/lang"))
            .unwrap_or_default();
        let codec = mpv
            .get_property::<String>(&format!("track-list/{i}/codec"))
            .unwrap_or_default();
        let is_default = mpv
            .get_property::<bool>(&format!("track-list/{i}/default"))
            .unwrap_or(false);
        let is_selected = mpv
            .get_property::<bool>(&format!("track-list/{i}/selected"))
            .unwrap_or(false)
            || current_aid == Some(id);

        let channels = mpv
            .get_property::<i64>(&format!("track-list/{i}/audio-channels"))
            .or_else(|_| mpv.get_property::<i64>(&format!("track-list/{i}/demux-channel-count")))
            .ok()
            .filter(|&c| c > 0)
            .map(|c| c as u32);

        audio_tracks.push(AudioTrackItem {
            id,
            title: if title.is_empty() {
                if !lang.is_empty() {
                    format!("Track {} ({})", id, lang)
                } else {
                    format!("Track {}", id)
                }
            } else {
                title
            },
            lang: if lang.is_empty() { "und".to_string() } else { lang },
            codec,
            channels,
            is_default,
            selected: is_selected,
        });
    }

    // Video tracks / quality variants:
    // HLS master playlists with separate audio (EXT-X-MEDIA) are exposed by mpv via `edition-list`,
    // while muxed multi-video containers use `track-list`.
    let mut video_tracks = Vec::new();
    let edition_count = mpv.get_property::<i64>("edition-list/count").unwrap_or(0);
    if edition_count > 1 {
        let current_edition = mpv.get_property::<i64>("current-edition").ok();
        for i in 0..edition_count {
            let id = mpv
                .get_property::<i64>(&format!("edition-list/{i}/id"))
                .unwrap_or(i);
            let title = mpv
                .get_property::<String>(&format!("edition-list/{i}/title"))
                .unwrap_or_default();
            let is_selected = current_edition == Some(id);

            // Try to parse WxH from edition title if present (e.g., "1920x1080")
            let (mut width, mut height) = parse_resolution_from_title(&title);
            let mut codec = String::new();
            let mut bitrate = None;
            if is_selected {
                if width.is_none() && video_w > 0 {
                    width = Some(video_w as u32);
                }
                if height.is_none() && video_h > 0 {
                    height = Some(video_h as u32);
                }
                codec = video_codec.clone();
                bitrate = mpv
                    .get_property::<i64>("video-bitrate")
                    .ok()
                    .filter(|&b| b > 0)
                    .map(|b| b as u64);
            }

            video_tracks.push(VideoTrackItem {
                id,
                title: if title.is_empty() {
                    format!("Quality {}", i + 1)
                } else {
                    title
                },
                codec,
                width,
                height,
                bitrate,
                selected: is_selected,
            });
        }
    } else {
        let current_vid = mpv.get_property::<i64>("vid").ok();
        for i in 0..track_count.max(0) {
            let track_type = mpv
                .get_property::<String>(&format!("track-list/{i}/type"))
                .unwrap_or_default();
            if track_type != "video" {
                continue;
            }

            let id = mpv
                .get_property::<i64>(&format!("track-list/{i}/id"))
                .unwrap_or(i + 1);
            let title = mpv
                .get_property::<String>(&format!("track-list/{i}/title"))
                .unwrap_or_default();
            let codec = mpv
                .get_property::<String>(&format!("track-list/{i}/codec"))
                .unwrap_or_default();
            let width = mpv
                .get_property::<i64>(&format!("track-list/{i}/demux-w"))
                .ok()
                .filter(|&w| w > 0)
                .map(|w| w as u32);
            let height = mpv
                .get_property::<i64>(&format!("track-list/{i}/demux-h"))
                .ok()
                .filter(|&h| h > 0)
                .map(|h| h as u32);
            let bitrate = mpv
                .get_property::<i64>(&format!("track-list/{i}/hls-bitrate"))
                .or_else(|_| mpv.get_property::<i64>(&format!("track-list/{i}/demux-bitrate")))
                .ok()
                .filter(|&b| b > 0)
                .map(|b| b as u64);
            let is_selected = mpv
                .get_property::<bool>(&format!("track-list/{i}/selected"))
                .unwrap_or(false)
                || current_vid == Some(id);

            video_tracks.push(VideoTrackItem {
                id,
                title,
                codec,
                width,
                height,
                bitrate,
                selected: is_selected,
            });
        }
    }

    let current_af: String = mpv.get_property("af").unwrap_or_default();
    let audio_normalized = current_af.contains("dynaudnorm") || current_af.contains("loudnorm");

    StreamMetadataPayload {
        chapters,
        embedded_subtitles,
        audio_tracks,
        video_tracks,
        video_w,
        video_h,
        video_codec,
        audio_codec,
        audio_channels,
        pixel_format,
        color_gamma,
        color_primaries,
        color_matrix,
        fps,
        audio_normalized,
    }
}

pub struct MpvEngine {
    events: Arc<dyn ShellEventSink>,
    presence: Option<Arc<DiscordPresenceManager>>,
    hwnd_provider: Option<Arc<dyn Fn() -> Option<isize> + Send + Sync>>,
    screenshot_dir: Option<PathBuf>,
    mpv: Arc<RwLock<Option<Arc<Mpv>>>>,
    is_video_ready: Arc<AtomicBool>,
    is_replacing: Arc<AtomicBool>,
    is_curved_display: Arc<AtomicBool>,
    has_explicit_subtitle: Arc<AtomicBool>,
    pending_subtitle: Arc<RwLock<Option<String>>>,
    pending_audio_track: Arc<RwLock<Option<i64>>>,
    active_config: Arc<RwLock<PlayerConfig>>,
    active_audio_device: Arc<RwLock<String>>,
}

impl MpvEngine {
    pub fn new(
        events: Arc<dyn ShellEventSink>,
        presence: Option<Arc<DiscordPresenceManager>>,
        hwnd_provider: Option<Arc<dyn Fn() -> Option<isize> + Send + Sync>>,
        screenshot_dir: Option<PathBuf>,
    ) -> Self {
        Self {
            events,
            presence,
            hwnd_provider,
            screenshot_dir,
            mpv: Arc::new(RwLock::new(None)),
            is_video_ready: Arc::new(AtomicBool::new(false)),
            is_replacing: Arc::new(AtomicBool::new(false)),
            is_curved_display: Arc::new(AtomicBool::new(false)),
            has_explicit_subtitle: Arc::new(AtomicBool::new(false)),
            pending_subtitle: Arc::new(RwLock::new(None)),
            pending_audio_track: Arc::new(RwLock::new(None)),
            active_config: Arc::new(RwLock::new(PlayerConfig::default())),
            active_audio_device: Arc::new(RwLock::new("auto".to_string())),
        }
    }

    fn ensure_initialized(&self) -> Result<(), String> {
        let is_uninit = self.mpv.read().map(|g| g.is_none()).unwrap_or(true);
        if is_uninit {
            if let Some(ref provider) = self.hwnd_provider {
                if let Some(hwnd) = provider() {
                    return self.init_window(hwnd);
                }
            }
        }
        Ok(())
    }
}

impl PlayerEngine for MpvEngine {
    fn init_window(&self, window_handle: isize) -> Result<(), String> {
        let mut mpv_guard = self.mpv.write().map_err(|e| e.to_string())?;
        if mpv_guard.is_some() {
            return Ok(()); // Already initialized
        }

        eprintln!("[shell:mpv] Initializing libmpv attached to HWND: 0x{:X}", window_handle);

        let initial_config = self.active_config.read().unwrap().clone();
        let initial_audio_dev = self.active_audio_device.read().unwrap().clone();

        let mpv_instance = Mpv::with_initializer(|init| {
            init.set_property("wid", window_handle as i64)?;
            if !initial_audio_dev.is_empty() && initial_audio_dev != "auto" {
                let _ = init.set_property("audio-device", initial_audio_dev.as_str());
            }
            init.set_property("title", "Delulu")?;
            init.set_property("audio-client-name", "Delulu")?;
            init.set_property("media-controls", "no")?;
            init.set_property("terminal", "no")?;
            init.set_property("quiet", "yes")?;
            init.set_property("audio-fallback-to-null", "yes")?;
            init.set_property("force-window", "no")?;
            init.set_property("idle", "yes")?;
            init.set_property("keep-open", "yes")?;
            init.set_property("osc", "no")?;
            init.set_property("osd-level", "0")?;
            init.set_property("input-default-bindings", "no")?;
            init.set_property("input-vo-keyboard", "no")?;
            let _ = init.set_property("cursor-autohide", "no");
            let _ = init.set_property("sub-auto", "no");
            let _ = init.set_property("sid", "no");
            init.set_property(
                "user-agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
            )?;

            // Hardware decoding
            let hwdec_mode = if initial_config.hardware_decoding {
                "auto-safe"
            } else {
                "no"
            };
            init.set_property("hwdec", hwdec_mode)?;

            // Multi-channel surround sound or stereo
            let audio_channels = if initial_config.surround_sound {
                "auto-safe"
            } else {
                "stereo"
            };
            init.set_property("audio-channels", audio_channels)?;

            // Allow volume boost up to 150% (same as Frame)
            init.set_property("volume-max", "150")?;
            let _ = init.set_property("screenshot-format", "png");
            if let Some(ref pic_dir) = self.screenshot_dir {
                let _ = init.set_property("screenshot-directory", pic_dir.to_string_lossy().as_ref());
            }

            // Stream network reconnection resilience (fast 5s fail-over, reconnect on 5xx, skip 429)
            init.set_property(
                "stream-lavf-o",
                "reconnect=1,reconnect_on_network_error=1,reconnect_on_http_error=5xx,reconnect_delay_max=5",
            )?;
            // Allow non-standard / HMAC-signed HLS segment extensions in libavformat
            let _ = init.set_property("demuxer-lavf-o", "allowed_extensions=ALL");

            // Video output: Direct3D 11 with gpu-next modern tone-mapping
            init.set_property("vo", "gpu-next,gpu,")?;
            init.set_property("gpu-context", "d3d11")?;

            // Ahead buffer size
            init.set_property("demuxer-max-bytes", initial_config.playback_buffer.as_str())?;
            init.set_property("demuxer-max-back-bytes", "64MiB")?;

            Ok(())
        })
        .map_err(|e| format!("Failed to initialize MPV: {:?}", e))?;

        let mpv_arc = Arc::new(mpv_instance);
        let _ = mpv_arc.set_property("sub-auto", "no");
        let _ = mpv_arc.set_property("sid", "no");
        let _ = mpv_arc.set_property("sub-visibility", "no");
        let _ = mpv_arc.set_property("sub-forced-only", "no");
        let event_client = mpv_arc.create_client(None).map_err(|e| format!("Failed to create event client: {:?}", e))?;

        // CRITICAL: Property observers MUST be registered on event_client so event_client.wait_event receives PropertyChange events!
        let props: &[(&str, Format)] = &[
            ("time-pos", Format::Double),
            ("duration", Format::Double),
            ("pause", Format::Flag),
            ("paused-for-cache", Format::Flag),
            ("seeking", Format::Flag),
            ("volume", Format::Double),
            ("demuxer-cache-time", Format::Double),
            ("dwidth", Format::Int64),
            ("video-format", Format::String),
        ];

        for (i, (name, fmt)) in props.iter().enumerate() {
            let _ = event_client.observe_property(name, *fmt, (i + 1) as u64);
        }

        let events = Arc::clone(&self.events);
        let presence = self.presence.clone();
        let ready_state = Arc::clone(&self.is_video_ready);
        let replacing_state = Arc::clone(&self.is_replacing);
        let explicit_sub_state = Arc::clone(&self.has_explicit_subtitle);
        let pending_sub_state = Arc::clone(&self.pending_subtitle);
        let pending_audio_state = Arc::clone(&self.pending_audio_track);

        // Spawn dedicated background event loop
        thread::spawn(move || {
            let mut last_pos: f64 = 0.0;
            let mut last_dur: f64 = 0.0;
            let mut last_buf: f64 = 0.0;
            let mut is_paused: bool = false;
            let mut is_paused_for_cache: bool = false;
            let mut is_seeking: bool = false;
            let mut volume: f64 = 100.0;
            let mut last_video_w: u64 = 0;

            loop {
                let event = match event_client.wait_event(0.1) {
                    Some(Ok(ev)) => ev,
                    Some(Err(err)) => {
                        eprintln!("[shell:mpv] Event error: {:?}", err);
                        ready_state.store(false, Ordering::SeqCst);
                        emit_payload(&*events, "player:video-ready", VideoReadyPayload { ready: false });
                        emit_payload(&*events, "player:ended", PlaybackEndedPayload {
                            reason: format!("Error: {:?}", err),
                        });
                        continue;
                    }
                    None => continue,
                };

                match event {
                    Event::FileLoaded => {
                        replacing_state.store(false, Ordering::SeqCst);
                        // Header & container parsed: metadata and duration are available for HUD badges,
                        // but the first video frame has NOT yet rendered to the Direct3D swapchain!
                        let pending_aid = *pending_audio_state.read().unwrap();
                        if let Some(aid) = pending_aid {
                            if aid <= 0 {
                                let _ = event_client.set_property("aid", "no");
                            } else {
                                let id_str = aid.to_string();
                                let _ = event_client.set_property("aid", aid).or_else(|_| event_client.set_property("aid", id_str.as_str()));
                            }
                        }

                        let pending = pending_sub_state.write().unwrap().take();
                        if let Some(ref sub_url) = pending {
                            let _ = event_client.set_property("sub-visibility", "yes");
                            if let Some(id_str) = sub_url.strip_prefix("embedded:") {
                                if let Ok(id) = id_str.parse::<i64>() {
                                    let _ = event_client.set_property("sid", id);
                                }
                            } else {
                                let _ = event_client.command("sub-add", &[sub_url.as_str(), "select"]);
                            }
                        } else if !explicit_sub_state.load(Ordering::SeqCst) {
                            let _ = event_client.set_property("sid", "no");
                            let _ = event_client.set_property("sub-visibility", "no");
                        }

                        if let Ok(dur) = event_client.get_property::<f64>("duration") {
                            if dur > 0.0 {
                                last_dur = dur;
                            }
                        }
                        emit_time(&*events, presence.as_ref(), last_pos, last_dur, last_buf);

                        let meta = extract_mpv_metadata(&event_client);
                        last_video_w = meta.video_w;
                        emit_payload(&*events, "player:metadata", meta);
                    }
                    Event::PlaybackRestart => {
                        // First video frame successfully painted to Direct3D swapchain!
                        let pending_aid = *pending_audio_state.read().unwrap();
                        if let Some(aid) = pending_aid {
                            if aid <= 0 {
                                let _ = event_client.set_property("aid", "no");
                            } else {
                                let id_str = aid.to_string();
                                let _ = event_client.set_property("aid", aid).or_else(|_| event_client.set_property("aid", id_str.as_str()));
                            }
                        }

                        let pending = pending_sub_state.write().unwrap().take();
                        if let Some(ref sub_url) = pending {
                            let _ = event_client.set_property("sub-visibility", "yes");
                            if let Some(id_str) = sub_url.strip_prefix("embedded:") {
                                if let Ok(id) = id_str.parse::<i64>() {
                                    let _ = event_client.set_property("sid", id);
                                }
                            } else {
                                let _ = event_client.command("sub-add", &[sub_url.as_str(), "select"]);
                            }
                        } else if !explicit_sub_state.load(Ordering::SeqCst) {
                            let _ = event_client.set_property("sid", "no");
                            let _ = event_client.set_property("sub-visibility", "no");
                        }
                        ready_state.store(true, Ordering::SeqCst);
                        is_seeking = false;
                        is_paused_for_cache = event_client.get_property::<bool>("paused-for-cache").unwrap_or(false);
                        is_paused = event_client.get_property::<bool>("pause").unwrap_or(is_paused);
                        if let Ok(pos) = event_client.get_property::<f64>("time-pos") {
                            last_pos = pos;
                        }
                        if let Ok(dur) = event_client.get_property::<f64>("duration") {
                            if dur > 0.0 {
                                last_dur = dur;
                            }
                        }
                        last_buf = event_client
                            .get_property::<f64>("demuxer-cache-time")
                            .ok()
                            .map(|t| t.max(last_pos))
                            .unwrap_or(last_pos);
                        let is_buffering = is_paused_for_cache;
                        emit_payload(&*events, "player:video-ready", VideoReadyPayload { ready: true });
                        emit_state(&*events, presence.as_ref(), !is_paused, is_buffering, volume);
                        emit_time(&*events, presence.as_ref(), last_pos, last_dur, last_buf);

                        let meta = extract_mpv_metadata(&event_client);
                        last_video_w = meta.video_w;
                        emit_payload(&*events, "player:metadata", meta);
                    }
                    Event::StartFile => {
                        ready_state.store(false, Ordering::SeqCst);
                        last_video_w = 0;
                        last_pos = 0.0;
                        last_dur = 0.0;
                        last_buf = 0.0;
                        is_seeking = false;
                        is_paused_for_cache = false;
                        emit_payload(&*events, "player:video-ready", VideoReadyPayload { ready: false });
                    }
                    Event::PropertyChange { name, change, .. } => {
                        match name {
                            "time-pos" => {
                                if let libmpv2::events::PropertyData::Double(pos) = change {
                                    last_pos = pos;
                                    if last_dur <= 0.0 {
                                        if let Ok(dur) = event_client.get_property::<f64>("duration") {
                                            if dur > 0.0 {
                                                last_dur = dur;
                                            }
                                        }
                                    }
                                    if let Ok(t) = event_client.get_property::<f64>("demuxer-cache-time") {
                                        last_buf = t.max(last_pos);
                                    } else if !is_seeking {
                                        last_buf = last_buf.max(last_pos);
                                    }
                                    emit_time(&*events, presence.as_ref(), last_pos, last_dur, last_buf);

                                    // Fail-safe: If time-pos is advancing (> 0) but ready_state was false,
                                    // ensure video-ready is immediately emitted so overlay and backdrop unblock.
                                    if !ready_state.load(Ordering::SeqCst) && last_pos > 0.0 {
                                        ready_state.store(true, Ordering::SeqCst);
                                        emit_payload(&*events, "player:video-ready", VideoReadyPayload { ready: true });
                                    }

                                    if last_video_w == 0 {
                                        let meta = extract_mpv_metadata(&event_client);
                                        if meta.video_w > 0 {
                                            last_video_w = meta.video_w;
                                            emit_payload(&*events, "player:metadata", meta);
                                        }
                                    }
                                }
                            }
                            "duration" => {
                                if let libmpv2::events::PropertyData::Double(dur) = change {
                                    if dur > 0.0 {
                                        last_dur = dur;
                                        emit_time(&*events, presence.as_ref(), last_pos, last_dur, last_buf);
                                    }
                                }
                            }
                            "demuxer-cache-time" => {
                                if let libmpv2::events::PropertyData::Double(cache_time) = change {
                                    last_buf = cache_time.max(last_pos);
                                    emit_time(&*events, presence.as_ref(), last_pos, last_dur, last_buf);
                                }
                            }
                            "dwidth" | "video-format" => {
                                let meta = extract_mpv_metadata(&event_client);
                                last_video_w = meta.video_w;
                                emit_payload(&*events, "player:metadata", meta);
                            }
                            "pause" => {
                                if let libmpv2::events::PropertyData::Flag(p) = change {
                                    is_paused = p;
                                    let is_buffering = is_paused_for_cache || is_seeking;
                                    emit_state(&*events, presence.as_ref(), !is_paused, is_buffering, volume);
                                }
                            }
                            "paused-for-cache" => {
                                if let libmpv2::events::PropertyData::Flag(b) = change {
                                    is_paused_for_cache = b;
                                    let is_buffering = is_paused_for_cache || is_seeking;
                                    emit_state(&*events, presence.as_ref(), !is_paused, is_buffering, volume);
                                }
                            }
                            "seeking" => {
                                if let libmpv2::events::PropertyData::Flag(s) = change {
                                    is_seeking = s;
                                    if !is_seeking {
                                        is_paused_for_cache = event_client.get_property::<bool>("paused-for-cache").unwrap_or(false);
                                        is_paused = event_client.get_property::<bool>("pause").unwrap_or(is_paused);
                                        if let Ok(pos) = event_client.get_property::<f64>("time-pos") {
                                            last_pos = pos;
                                        }
                                        last_buf = event_client
                                            .get_property::<f64>("demuxer-cache-time")
                                            .ok()
                                            .map(|t| t.max(last_pos))
                                            .unwrap_or(last_pos);
                                        emit_time(&*events, presence.as_ref(), last_pos, last_dur, last_buf);
                                    }
                                    let is_buffering = is_paused_for_cache || is_seeking;
                                    emit_state(&*events, presence.as_ref(), !is_paused, is_buffering, volume);
                                }
                            }
                            "volume" => {
                                if let libmpv2::events::PropertyData::Double(v) = change {
                                    volume = v;
                                    let is_buffering = is_paused_for_cache || is_seeking;
                                    emit_state(&*events, presence.as_ref(), !is_paused, is_buffering, volume);
                                }
                            }
                            _ => {}
                        }
                    }
                    Event::EndFile(reason) => {
                        ready_state.store(false, Ordering::SeqCst);
                        emit_payload(&*events, "player:video-ready", VideoReadyPayload { ready: false });
                        let reason_str = match reason {
                            libmpv2::mpv_end_file_reason::Eof => "eof".to_string(),
                            libmpv2::mpv_end_file_reason::Stop => "stop".to_string(),
                            libmpv2::mpv_end_file_reason::Quit => "quit".to_string(),
                            libmpv2::mpv_end_file_reason::Error => "error".to_string(),
                            libmpv2::mpv_end_file_reason::Redirect => "redirect".to_string(),
                            other => format!("{:?}", other),
                        };
                        emit_payload(&*events, "player:ended", PlaybackEndedPayload {
                            reason: reason_str,
                        });
                        let skip_clear = matches!(reason, libmpv2::mpv_end_file_reason::Redirect)
                            || (matches!(reason, libmpv2::mpv_end_file_reason::Stop)
                                && replacing_state.swap(false, Ordering::SeqCst));
                        if !skip_clear {
                            clear_presence(presence.as_ref());
                        }
                    }
                    Event::Shutdown => break,
                    _ => {}
                }
            }
        });

        *mpv_guard = Some(mpv_arc);
        Ok(())
    }

    fn load(&self, url: &str, _title: &str, start_time: Option<f64>) -> Result<(), String> {
        let _ = self.ensure_initialized();
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV is not initialized yet. Call init_window first.".to_string())?;

        // 1. Immediately flush any previous stream pipeline and guard with solid black
        self.has_explicit_subtitle.store(false, Ordering::SeqCst);
        *self.pending_subtitle.write().unwrap() = None;
        *self.pending_audio_track.write().unwrap() = None;
        let _ = mpv.set_property("aid", "auto");
        let _ = mpv.set_property("sid", "no");
        let _ = mpv.set_property("sub-visibility", "no");
        self.is_video_ready.store(false, Ordering::SeqCst);
        emit_payload(&*self.events, "player:video-ready", VideoReadyPayload { ready: false });

        // 2. Load the file (reset per-file zoom from any Ctrl+Scroll zooming)
        // Guard EndFile(Stop) from `loadfile replace` so switching sources doesn't wipe Discord presence.
        self.is_replacing.store(true, Ordering::SeqCst);
        let _ = mpv.set_property("video-zoom", 0.0);
        let load_res = if let Some(start) = start_time {
            let start_opt = format!("start={}", start);
            mpv.command("loadfile", &[url, "replace", &start_opt])
        } else {
            mpv.command("loadfile", &[url, "replace"])
        };
        if let Err(e) = load_res {
            self.is_replacing.store(false, Ordering::SeqCst);
            return Err(format!("Failed to load file: {:?}", e));
        }

        // 3. Unpause
        let _ = mpv.set_property("pause", false);

        Ok(())
    }

    fn play(&self) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV not initialized".to_string())?;
        mpv.set_property("pause", false).map_err(|e| format!("{:?}", e))
    }

    fn pause(&self) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV not initialized".to_string())?;
        mpv.set_property("pause", true).map_err(|e| format!("{:?}", e))
    }

    fn toggle_pause(&self) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV not initialized".to_string())?;
        let is_paused: bool = mpv.get_property("pause").unwrap_or(false);
        mpv.set_property("pause", !is_paused).map_err(|e| format!("{:?}", e))
    }

    fn seek(&self, seconds: f64, exact: Option<bool>) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV not initialized".to_string())?;
        let pos_str = seconds.to_string();
        let mode = if exact.unwrap_or(true) {
            "absolute+exact"
        } else {
            "absolute+keyframes"
        };
        mpv.command("seek", &[&pos_str, mode])
            .map_err(|e| format!("{:?}", e))
    }

    fn seek_relative(&self, delta_secs: f64) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV not initialized".to_string())?;
        let s = delta_secs.to_string();
        mpv.command("seek", &[&s, "relative+exact"])
            .map_err(|e| format!("{:?}", e))
    }

    fn set_volume(&self, volume: f64) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV not initialized".to_string())?;
        mpv.set_property("volume", volume)
            .map_err(|e| format!("{:?}", e))
    }

    fn set_zoom(&self, zoom: f64) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV not initialized".to_string())?;
        mpv.set_property("video-zoom", zoom)
            .map_err(|e| format!("{:?}", e))
    }

    fn apply_config(&self, config: &PlayerConfig) -> Result<(), String> {
        *self.active_config.write().unwrap() = config.clone();
        let _ = self.ensure_initialized();
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        if let Some(ref mpv) = *guard {
            // 1. Hardware Decoding
            let hwdec = if config.hardware_decoding { "auto-safe" } else { "no" };
            let _ = mpv.set_property("hwdec", hwdec);

            // 2. Surround Sound
            let channels = if config.surround_sound { "auto-safe" } else { "stereo" };
            let _ = mpv.set_property("audio-channels", channels);

            // 3. Playback Buffer
            let _ = mpv.set_property("demuxer-max-bytes", config.playback_buffer.as_str());

            // 4. NVIDIA GPU Video Processing (RTX Super Resolution)
            if config.nvidia_gpu_processing {
                let _ = mpv.set_property("vf", "d3d11vpp=scaling-mode=nvidia:scale=1.0");
            } else {
                let _ = mpv.set_property("vf", "");
            }

            // 5. Subtitle Appearance Styling (Colors, Background Box, Outline, Scale)
            if let Some(ref color) = config.sub_color {
                apply_mpv_sub_color(mpv, color);
            }
            if let Some(ref outline_color) = config.sub_outline_color {
                apply_mpv_sub_outline_color(mpv, outline_color);
            }
            if let Some(ref size) = config.sub_size {
                let scale = parse_sub_scale(size);
                let _ = mpv.set_property("sub-scale", scale);
            }
        }
        Ok(())
    }

    fn stop(&self) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        if let Some(ref mpv) = *guard {
            self.has_explicit_subtitle.store(false, Ordering::SeqCst);
            *self.pending_subtitle.write().unwrap() = None;
            self.is_replacing.store(false, Ordering::SeqCst);
            self.is_video_ready.store(false, Ordering::SeqCst);
            emit_payload(&*self.events, "player:video-ready", VideoReadyPayload { ready: false });
            clear_presence(self.presence.as_ref());
            let _ = mpv.command("stop", &[]);
            let _ = mpv.command("change-list", &["glsl-shaders", "clr", ""]);
            self.is_curved_display.store(false, Ordering::SeqCst);
            // Forget per-session state: the next video must start fresh (100% volume,
            // no zoom), not inherit whatever the previous video was left at.
            let _ = mpv.set_property("volume", 100.0);
            let _ = mpv.set_property("video-zoom", 0.0);
            let _ = mpv.set_property("speed", 1.0);
            let _ = mpv.set_property("video-rotate", 0i64);
            let _ = mpv.set_property("video-aspect-override", "-1");
            let _ = mpv.set_property("deinterlace", false);
            let _ = mpv.set_property("af", "");
            let _ = mpv.set_property("sid", "no");
            let _ = mpv.set_property("sub-visibility", "no");
        }
        Ok(())
    }

    fn get_metadata(&self) -> Result<StreamMetadataPayload, String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV is not initialized".to_string())?;
        Ok(extract_mpv_metadata(mpv))
    }

    fn get_audio_devices(&self) -> Result<Vec<AudioDevice>, String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV is not initialized".to_string())?;

        let count = mpv.get_property::<i64>("audio-device-list/count").unwrap_or(0);
        let mut devices = Vec::new();
        if count > 0 {
            for i in 0..count {
                if let Ok(name) = mpv.get_property::<String>(&format!("audio-device-list/{i}/name")) {
                    let description = mpv
                        .get_property::<String>(&format!("audio-device-list/{i}/description"))
                        .unwrap_or_else(|_| name.clone());
                    devices.push(AudioDevice { name, description });
                }
            }
        } else {
            for i in 0..32 {
                if let Ok(name) = mpv.get_property::<String>(&format!("audio-device-list/{i}/name")) {
                    let description = mpv
                        .get_property::<String>(&format!("audio-device-list/{i}/description"))
                        .unwrap_or_else(|_| name.clone());
                    devices.push(AudioDevice { name, description });
                } else {
                    break;
                }
            }
        }
        Ok(devices)
    }

    fn get_current_audio_device(&self) -> Result<String, String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        if let Some(ref mpv) = *guard {
            if let Ok(cur) = mpv.get_property::<String>("audio-device") {
                return Ok(cur);
            }
        }
        Ok(self.active_audio_device.read().unwrap().clone())
    }

    fn set_audio_device(&self, name: &str) -> Result<(), String> {
        *self.active_audio_device.write().unwrap() = name.to_string();
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        if let Some(ref mpv) = *guard {
            mpv.set_property("audio-device", name).map_err(|e| format!("{:?}", e))?;
        }
        Ok(())
    }

    fn toggle_curved_display(&self, enabled: bool) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        if let Some(ref mpv) = *guard {
            if enabled {
                const SHADER_SRC: &str = include_str!("../../shaders/virtual_curve.glsl");
                let temp_path = std::env::temp_dir().join("delulu_virtual_curve.glsl");
                let _ = std::fs::write(&temp_path, SHADER_SRC);
                let path_str = temp_path.to_string_lossy().replace('\\', "/");
                mpv.command("change-list", &["glsl-shaders", "set", &path_str])
                    .map_err(|e| format!("{:?}", e))?;
            } else {
                mpv.command("change-list", &["glsl-shaders", "clr", ""])
                    .map_err(|e| format!("{:?}", e))?;
            }
            self.is_curved_display.store(enabled, Ordering::SeqCst);
        }
        Ok(())
    }

    fn set_subtitle(&self, url: Option<&str>) -> Result<(), String> {
        let _ = self.ensure_initialized();
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        if let Some(ref mpv) = *guard {
            if let Some(u) = url {
                let trimmed = u.trim();
                if !trimmed.is_empty() {
                    self.has_explicit_subtitle.store(true, Ordering::SeqCst);
                    *self.pending_subtitle.write().unwrap() = Some(trimmed.to_string());
                    let _ = mpv.set_property("sub-visibility", "yes");
                    if let Some(id_str) = trimmed.strip_prefix("embedded:") {
                        if let Ok(id) = id_str.parse::<i64>() {
                            let _ = mpv.set_property("sid", id);
                            return Ok(());
                        }
                    }
                    // Attempt sub-add immediately. If file is not yet demuxed/idle,
                    // it is safely queued in self.pending_subtitle and will apply on FileLoaded.
                    let _ = mpv.command("sub-add", &[trimmed, "select"]);
                    return Ok(());
                }
            }
            self.has_explicit_subtitle.store(false, Ordering::SeqCst);
            *self.pending_subtitle.write().unwrap() = None;
            let _ = mpv.set_property("sub-visibility", "no");
            let _ = mpv.set_property("sid", "no");
        }
        Ok(())
    }

    fn set_subtitle_delay(&self, delay: f64) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        if let Some(ref mpv) = *guard {
            mpv.set_property("sub-delay", delay).map_err(|e| format!("{:?}", e))?;
        }
        Ok(())
    }

    fn set_subtitle_scale(&self, scale: f64) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        if let Some(ref mpv) = *guard {
            mpv.set_property("sub-scale", scale).map_err(|e| format!("{:?}", e))?;
        }
        Ok(())
    }

    fn set_subtitle_position(&self, pos: i64) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        if let Some(ref mpv) = *guard {
            // Keep sub-pos bottom-aligned (100) so sub-margin-y (px from bottom) moves subtitles consistently upward.
            let _ = mpv.set_property("sub-pos", 100_i64);
            let _ = mpv.set_property("sub-margin-y", pos.clamp(0, 200));
        }
        Ok(())
    }

    fn set_subtitle_styles(
        &self,
        color: Option<&str>,
        _bg_color: Option<&str>,
        outline_color: Option<&str>,
        scale: Option<f64>,
    ) -> Result<(), String> {
        let _ = self.ensure_initialized();
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        if let Some(ref mpv) = *guard {
            if let Some(c) = color {
                apply_mpv_sub_color(mpv, c);
            }
            if let Some(out) = outline_color {
                apply_mpv_sub_outline_color(mpv, out);
            }
            if let Some(s) = scale {
                let _ = mpv.set_property("sub-scale", s);
            }
        }
        Ok(())
    }

    fn set_audio_track(&self, id: i64) -> Result<(), String> {
        let _ = self.ensure_initialized();
        *self.pending_audio_track.write().unwrap() = Some(id);
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        if let Some(ref mpv) = *guard {
            if id <= 0 {
                let _ = mpv.set_property("aid", "no");
            } else {
                let id_str = id.to_string();
                let _ = mpv.set_property("aid", id).or_else(|_| mpv.set_property("aid", id_str.as_str()));
            }
        }
        Ok(())
    }

    fn set_video_track(&self, id: i64) -> Result<(), String> {
        let _ = self.ensure_initialized();
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        if let Some(ref mpv) = *guard {
            let edition_count = mpv.get_property::<i64>("edition-list/count").unwrap_or(0);
            if edition_count > 1 {
                if id < 0 {
                    let _ = mpv.set_property("edition", "auto");
                } else {
                    let id_str = id.to_string();
                    let _ = mpv.set_property("edition", id).or_else(|_| mpv.set_property("edition", id_str.as_str()));
                }
            } else if id <= 0 {
                let _ = mpv.set_property("vid", "auto");
            } else {
                let id_str = id.to_string();
                let _ = mpv.set_property("vid", id).or_else(|_| mpv.set_property("vid", id_str.as_str()));
            }
        }
        Ok(())
    }

    fn set_speed(&self, speed: f64) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV is not initialized".to_string())?;
        let clamped = speed.clamp(0.01, 100.0);
        mpv.set_property("speed", clamped)
            .map_err(|e| format!("{:?}", e))
    }

    fn set_video_rotate(&self, degrees: i64) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV is not initialized".to_string())?;
        let valid = match degrees {
            0 | 90 | 180 | 270 => degrees,
            _ => 0,
        };
        mpv.set_property("video-rotate", valid)
            .map_err(|e| format!("{:?}", e))
    }

    fn set_aspect_ratio(&self, ratio: &str) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV is not initialized".to_string())?;
        mpv.set_property("video-aspect-override", ratio)
            .map_err(|e| format!("{:?}", e))
    }

    fn set_deinterlace(&self, enabled: bool) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV is not initialized".to_string())?;
        mpv.set_property("deinterlace", enabled)
            .map_err(|e| format!("{:?}", e))
    }

    fn toggle_audio_normalization(&self) -> Result<bool, String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV is not initialized".to_string())?;
        let current_af: String = mpv.get_property("af").unwrap_or_default();
        if current_af.contains("dynaudnorm") || current_af.contains("loudnorm") {
            mpv.set_property("af", "")
                .map_err(|e| format!("{:?}", e))?;
            Ok(false)
        } else {
            mpv.set_property("af", "lavfi=[dynaudnorm=f=75:g=25:p=0.95]")
                .map_err(|e| format!("{:?}", e))?;
            Ok(true)
        }
    }

    fn screenshot(&self, filepath: Option<&str>, include_subtitles: bool) -> Result<(), String> {
        let guard = self.mpv.read().map_err(|e| e.to_string())?;
        let mpv = guard.as_ref().ok_or_else(|| "MPV is not initialized".to_string())?;
        let mode = if include_subtitles { "subtitles" } else { "video" };
        if let (Some(raw_name), Some(ref dir)) = (filepath, &self.screenshot_dir) {
            let file_name = std::path::Path::new(raw_name)
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|n| !n.is_empty() && !n.contains(".."))
                .ok_or_else(|| "Invalid screenshot filename".to_string())?;
            let target = dir.join(file_name);
            let target_str = target.to_string_lossy();
            mpv.command("screenshot-to-file", &[target_str.as_ref(), mode])
                .map_err(|e| format!("{:?}", e))?;
        } else {
            mpv.command("screenshot", &[mode])
                .map_err(|e| format!("{:?}", e))?;
        }
        Ok(())
    }
}

fn parse_sub_scale(size_str: &str) -> f64 {
    let trimmed = size_str.trim().trim_end_matches('%');
    if let Ok(val) = trimmed.parse::<f64>() {
        if val > 10.0 {
            val / 100.0
        } else {
            val
        }
    } else {
        1.0
    }
}

fn apply_mpv_sub_color(mpv: &Mpv, color: &str) {
    let trimmed = color.trim();
    if !trimmed.is_empty() {
        let _ = mpv.set_property("sub-color", trimmed);
    }
}

fn apply_mpv_sub_outline_color(mpv: &Mpv, outline_color: &str) {
    let trimmed = outline_color.trim();
    if trimmed.eq_ignore_ascii_case("transparent") || trimmed == "rgba(0, 0, 0, 0)" {
        let _ = mpv.set_property("sub-border-color", "#00000000");
        let _ = mpv.set_property("sub-border-size", 0.0);
    } else if !trimmed.is_empty() {
        let _ = mpv.set_property("sub-border-color", trimmed);
        let _ = mpv.set_property("sub-border-size", 3.0);
    }
}

