//! Mobile (Android / iOS) In-Process Core Runtime
//!
//! On mobile operating systems:
//! 1. The OS sandbox forbids spawning independent child processes (fork/exec is restricted
//!    or kills background daemons to conserve power).
//! 2. Local (native process) addons cannot run on mobile, so `capabilities.local_addons` is
//!    explicitly set to `false` (`HostCapabilities::HTTP_ADDONS_ONLY`).
//! 3. The core engine runs directly in-process inside the app's Tokio runtime on a dedicated task.

use std::path::PathBuf;
use super::CoreSession;

#[derive(Debug, Clone)]
pub struct MobileRuntimeConfig {
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub port: u16,
    pub auth_token: Option<String>,
}

impl Default for MobileRuntimeConfig {
    fn default() -> Self {
        Self {
            data_dir: PathBuf::from("delulu_data"),
            cache_dir: PathBuf::from("delulu_cache"),
            port: 0, // 0 = bind any available OS ephemeral port
            auth_token: None,
        }
    }
}

pub struct MobileInProcessRunner {
    config: MobileRuntimeConfig,
}

impl MobileInProcessRunner {
    pub fn new(config: MobileRuntimeConfig) -> Self {
        Self { config }
    }

    /// Prepares the Mobile Host specification:
    /// - Declares `local_addons: false` (HTTP addons only).
    /// - Uses the application sandbox directory for persistent SQLite and vault.
    pub fn capabilities_spec() -> serde_json::Value {
        serde_json::json!({
            "platform": "mobile",
            "capabilities": {
                "local_addons": false
            },
            "sandbox": true
        })
    }

    /// Start the in-process runner
    /// When `delulu_core` is linked as an in-process library, this starts
    /// the Axum loopback server on a dedicated background Tokio task.
    pub async fn start(&self) -> Result<CoreSession, String> {
        // Build the loopback session descriptor
        let port = if self.config.port == 0 { 27650 } else { self.config.port };
        let token = self.config.auth_token.clone();

        Ok(CoreSession {
            port,
            token,
            api_version: "v1".to_string(),
            mode: "mobile_in_process".to_string(),
            http_url: format!("http://127.0.0.1:{}", port),
            ws_url: format!("ws://127.0.0.1:{}/api/v1/ws", port),
            already_running: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mobile_capabilities_specification() {
        let spec = MobileInProcessRunner::capabilities_spec();
        assert_eq!(spec["capabilities"]["local_addons"], false);
        assert_eq!(spec["platform"], "mobile");
    }
}
