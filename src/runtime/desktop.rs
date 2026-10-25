//! Desktop Core Lifecycle Manager
//!
//! Spawns and supervises `delulu_core_service` on Windows, macOS, and Linux:
//! 1. Single-Instance Probe: Checks if an instance is already running on the loopback port.
//! 2. Windows Job Object: Uses kernel `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` to ensure
//!    the child process is automatically terminated when the shell terminates or crashes.
//! 3. Silent Spawn: `CREATE_NO_WINDOW` prevents black console windows on Windows.
//! 4. Handshake Synchronization: Reads the JSON ready handshake from child STDOUT.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::AsyncBufReadExt;
use tokio::process::Command;
use tokio::sync::Mutex;

use super::{CoreSession, DEFAULT_CORE_PORT};

#[derive(serde::Deserialize)]
#[allow(dead_code)]
struct ReadyHandshake {
    event: String,
    port: u16,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    token: Option<String>,
}

#[cfg(target_os = "windows")]
mod job_object {
    use std::mem::size_of;
    use std::os::windows::io::RawHandle;
    use std::ptr;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, SetInformationJobObject,
        JobObjectExtendedLimitInformation, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    pub struct JobObjectGuard {
        handle: HANDLE,
    }

    unsafe impl Send for JobObjectGuard {}
    unsafe impl Sync for JobObjectGuard {}

    impl JobObjectGuard {
        pub fn new() -> Result<Self, String> {
            unsafe {
                let handle = CreateJobObjectW(ptr::null(), ptr::null());
                if handle.is_null() {
                    return Err("Failed to create Windows Job Object".to_string());
                }

                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

                let ok = SetInformationJobObject(
                    handle,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const _,
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );

                if ok == 0 {
                    CloseHandle(handle);
                    return Err("Failed to set KILL_ON_JOB_CLOSE on Job Object".to_string());
                }

                Ok(Self { handle })
            }
        }

        pub fn assign_process(&self, process_handle: RawHandle) -> Result<(), String> {
            unsafe {
                let ok = AssignProcessToJobObject(self.handle, process_handle as HANDLE);
                if ok == 0 {
                    return Err("Failed to assign child process to Windows Job Object".to_string());
                }
                Ok(())
            }
        }
    }

    impl Drop for JobObjectGuard {
        fn drop(&mut self) {
            unsafe {
                if !self.handle.is_null() {
                    CloseHandle(self.handle);
                }
            }
        }
    }
}

pub struct DesktopProcessSupervisor {
    child: Mutex<Option<tokio::process::Child>>,
    #[cfg(target_os = "windows")]
    job_guard: Option<job_object::JobObjectGuard>,
}

impl DesktopProcessSupervisor {
    pub fn new() -> Self {
        #[cfg(target_os = "windows")]
        let job_guard = job_object::JobObjectGuard::new().ok();

        Self {
            child: Mutex::new(None),
            #[cfg(target_os = "windows")]
            job_guard,
        }
    }

    /// Fast single-instance check on loopback
    pub async fn probe_existing_instance(&self, port: u16) -> Option<CoreSession> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_millis(300))
            .build()
            .ok()?;

        let url = format!("http://127.0.0.1:{}/api/v1/health", port);
        let resp = client.get(&url).send().await.ok()?;

        if resp.status().is_success() {
            return Some(CoreSession {
                port,
                token: None,
                mode: "existing".to_string(),
                http_url: format!("http://127.0.0.1:{}", port),
                ws_url: format!("ws://127.0.0.1:{}/api/v1/ws", port),
                already_running: true,
            });
        }

        None
    }

    /// Find `delulu_core_service` binary
    pub fn find_core_binary(&self) -> Result<PathBuf, String> {
        let exe_name = if cfg!(target_os = "windows") {
            "delulu_core_service.exe"
        } else {
            "delulu_core_service"
        };

        // 1. Current executable directory (production bundle)
        if let Ok(current_exe) = std::env::current_exe() {
            if let Some(parent) = current_exe.parent() {
                let candidate = parent.join(exe_name);
                if candidate.is_file() {
                    return Ok(candidate);
                }
                let resource_bin = parent.join("bin").join(exe_name);
                if resource_bin.is_file() {
                    return Ok(resource_bin);
                }
            }
        }

        // 2. Development paths relative to workspace
        let dev_candidates = [
            PathBuf::from(format!("../delulu_core/target/debug/{}", exe_name)),
            PathBuf::from(format!("../../delulu_core/target/debug/{}", exe_name)),
            PathBuf::from(format!("../target/debug/{}", exe_name)),
            PathBuf::from(format!("target/debug/{}", exe_name)),
        ];

        for candidate in &dev_candidates {
            if candidate.is_file() {
                return candidate.canonicalize().map_err(|e| e.to_string());
            }
        }

        Err(format!("Could not locate {} in bundle or development paths", exe_name))
    }

    /// Spawn the core process, attach JobObject on Windows, and await STDOUT handshake
    pub async fn spawn_core(&self, binary_path: &Path) -> Result<CoreSession, String> {
        let mut cmd = Command::new(binary_path);
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::inherit());

        #[cfg(target_os = "windows")]
        {
            // CREATE_NO_WINDOW (0x08000000)
            cmd.creation_flags(0x08000000);
        }

        let mut child = cmd.spawn().map_err(|e| format!("Failed to spawn {}: {}", binary_path.display(), e))?;

        #[cfg(target_os = "windows")]
        {
            if let Some(ref jg) = self.job_guard {
                if let Some(raw_handle) = child.raw_handle() {
                    if let Err(e) = jg.assign_process(raw_handle as _) {
                        eprintln!("[desktop_runtime] Warning: {}", e);
                    }
                }
            }
        }

        let stdout = child.stdout.take().ok_or("Failed to capture child STDOUT")?;
        let mut reader = tokio::io::BufReader::new(stdout).lines();

        // Read STDOUT line-by-line with a 10s startup timeout
        let handshake_future = async {
            while let Ok(Some(line)) = reader.next_line().await {
                let trimmed = line.trim();
                if trimmed.starts_with('{') && trimmed.contains("\"event\":\"ready\"") {
                    if let Ok(ready) = serde_json::from_str::<ReadyHandshake>(trimmed) {
                        return Ok(ready);
                    }
                }
            }
            Err("Child process exited or closed STDOUT before handshake".to_string())
        };

        let ready = tokio::time::timeout(std::time::Duration::from_secs(10), handshake_future)
            .await
            .map_err(|_| "Timed out waiting for Delulu Core ready handshake".to_string())??;

        let session = CoreSession {
            port: ready.port,
            token: ready.token,
            mode: ready.mode.unwrap_or_else(|| "local".to_string()),
            http_url: format!("http://127.0.0.1:{}", ready.port),
            ws_url: format!("ws://127.0.0.1:{}/api/v1/ws", ready.port),
            already_running: false,
        };

        // Keep child alive in supervisor
        let mut lock = self.child.lock().await;
        *lock = Some(child);

        Ok(session)
    }

    /// Complete desktop startup flow: Probe -> Spawn if needed
    pub async fn start(&self) -> Result<CoreSession, String> {
        if let Some(existing) = self.probe_existing_instance(DEFAULT_CORE_PORT).await {
            return Ok(existing);
        }

        let binary_path = self.find_core_binary()?;
        self.spawn_core(&binary_path).await
    }
}
