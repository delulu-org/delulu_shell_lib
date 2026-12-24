#[cfg(target_os = "windows")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
#[cfg(target_os = "windows")]
use serde_json::json;
use serde_json::Value;

#[cfg(target_os = "windows")]
use super::payload::APPLICATION_ID;
use super::payload::{clear_activity_frame, set_activity_frame};

/// Platform-agnostic transport contract for Discord Rich Presence.
///
/// Desktop uses local named pipes / Unix sockets (`DesktopIpcTransport`).
/// Mobile (Android) can register a thin Kotlin AIDL bridge via
/// [`register_mobile_transport`] without touching any payload or manager logic.
pub trait DiscordTransport: Send + Sync {
    fn is_open(&self) -> bool;
    fn send_frame(&self, frame_json: &str) -> bool;
    fn close(&self);

    fn set_activity(&self, activity: Value, pid: u32, nonce: &str) -> bool {
        if !self.is_open() {
            return false;
        }
        let frame = set_activity_frame(activity, pid, nonce);
        self.send_frame(&frame)
    }

    fn clear_activity(&self, pid: u32, nonce: &str) -> bool {
        if !self.is_open() {
            return false;
        }
        let frame = clear_activity_frame(pid, nonce);
        self.send_frame(&frame)
    }
}

pub type MobileTransportFactory = Box<dyn Fn() -> Option<Box<dyn DiscordTransport>> + Send + Sync>;

static MOBILE_FACTORY: OnceLock<MobileTransportFactory> = OnceLock::new();

/// Allows `delulu_mobile` (e.g. via JNI/Kotlin AIDL) to plug in its native transport.
pub fn register_mobile_transport<F>(factory: F)
where
    F: Fn() -> Option<Box<dyn DiscordTransport>> + Send + Sync + 'static,
{
    let _ = MOBILE_FACTORY.set(Box::new(factory));
}

pub fn connect_default() -> Option<Box<dyn DiscordTransport>> {
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    {
        if let Some(ipc) = desktop::DesktopIpcTransport::connect() {
            return Some(Box::new(ipc));
        }
    }
    if let Some(factory) = MOBILE_FACTORY.get() {
        return factory();
    }
    None
}

#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
mod desktop {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::Mutex;

    const OP_HANDSHAKE: u32 = 0;
    const OP_FRAME: u32 = 1;

    #[cfg(target_os = "windows")]
    type PipeStream = std::fs::File;
    #[cfg(not(target_os = "windows"))]
    type PipeStream = std::os::unix::net::UnixStream;

    pub struct DesktopIpcTransport {
        stream: Mutex<PipeStream>,
        open: AtomicBool,
    }

    impl DesktopIpcTransport {
        pub fn connect() -> Option<Self> {
            for slot in 0..10 {
                let Some(mut stream) = open_ipc_slot(slot) else {
                    continue;
                };
                let handshake = json!({
                    "v": 1,
                    "client_id": APPLICATION_ID,
                })
                .to_string();

                if write_packet(&mut stream, OP_HANDSHAKE, &handshake).is_ok()
                    && read_packet_nonfatal(&mut stream).is_ok()
                {
                    return Some(Self {
                        stream: Mutex::new(stream),
                        open: AtomicBool::new(true),
                    });
                }
            }
            None
        }
    }

    impl DiscordTransport for DesktopIpcTransport {
        fn is_open(&self) -> bool {
            self.open.load(Ordering::Relaxed)
        }

        fn send_frame(&self, frame_json: &str) -> bool {
            if !self.is_open() {
                return false;
            }
            let Ok(mut guard) = self.stream.lock() else {
                self.open.store(false, Ordering::Relaxed);
                return false;
            };
            if write_packet(&mut *guard, OP_FRAME, frame_json).is_err() {
                self.open.store(false, Ordering::Relaxed);
                return false;
            }
            // Drain the ack so the pipe buffer never stalls on repeated updates.
            if read_packet_nonfatal(&mut *guard).is_err() {
                self.open.store(false, Ordering::Relaxed);
                return false;
            }
            true
        }

        fn close(&self) {
            self.open.store(false, Ordering::Relaxed);
        }
    }

    fn write_packet<W: Write>(w: &mut W, opcode: u32, payload: &str) -> std::io::Result<()> {
        let bytes = payload.as_bytes();
        let len = bytes.len() as u32;
        w.write_all(&opcode.to_le_bytes())?;
        w.write_all(&len.to_le_bytes())?;
        w.write_all(bytes)?;
        w.flush()
    }

    fn read_packet_nonfatal<R: Read>(r: &mut R) -> std::io::Result<()> {
        let mut header = [0u8; 8];
        r.read_exact(&mut header)?;
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        // Guard against malformed IPC frames.
        if len > 1_048_576 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Discord IPC frame too large",
            ));
        }
        let mut body = vec![0u8; len];
        r.read_exact(&mut body)?;
        Ok(())
    }

    #[cfg(target_os = "windows")]
    fn open_ipc_slot(slot: u8) -> Option<PipeStream> {
        let path = format!(r"\\.\pipe\discord-ipc-{slot}");
        std::fs::OpenOptions::new().read(true).write(true).open(path).ok()
    }

    #[cfg(not(target_os = "windows"))]
    fn open_ipc_slot(slot: u8) -> Option<PipeStream> {
        let dirs = [
            std::env::var("XDG_RUNTIME_DIR").ok(),
            std::env::var("TMPDIR").ok(),
            Some("/tmp".to_string()),
        ];
        for dir in dirs.into_iter().flatten() {
            let path = std::path::PathBuf::from(dir).join(format!("discord-ipc-{slot}"));
            if let Ok(stream) = std::os::unix::net::UnixStream::connect(path) {
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(2)));
                return Some(stream);
            }
        }
        None
    }
}
