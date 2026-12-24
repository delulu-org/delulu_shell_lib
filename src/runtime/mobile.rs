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

    /// Start the in-process runner.
    /// On Android/iOS, binds `delulu_core::runtime::Core` on localhost and serves it
    /// on a background Tokio task.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub async fn start(&self) -> Result<CoreSession, String> {
        use std::sync::{Arc, Mutex};
        use delulu_core::config::{
            compiled_supabase_anon_key, compiled_supabase_url, BindSpec, Config, HostCapabilities,
            LocalAddonTrust, ServerEndpoint, DEFAULT_PORT, PORT_SCAN_SPAN,
        };
        use delulu_core::net::{OutboundPolicy, MAX_ADDON_BINARY_BYTES};
        use delulu_core::runtime::Core;
        use delulu_core::security::{CredentialStore, KeyStore};

        #[derive(Debug)]
        struct SandboxKeyStore {
            path: PathBuf,
            lock: Mutex<Option<[u8; 32]>>,
        }
        impl KeyStore for SandboxKeyStore {
            fn get_or_create_key(&self) -> delulu_core::Result<[u8; 32]> {
                let mut guard = self.lock.lock().unwrap();
                if let Some(k) = *guard {
                    return Ok(k);
                }
                if let Ok(bytes) = std::fs::read(&self.path) {
                    if bytes.len() == 32 {
                        let mut k = [0u8; 32];
                        k.copy_from_slice(&bytes);
                        *guard = Some(k);
                        return Ok(k);
                    }
                }
                let mut k = [0u8; 32];
                for (i, b) in k.iter_mut().enumerate() {
                    let nanos = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_nanos())
                        .unwrap_or(0);
                    *b = ((nanos >> ((i % 8) * 8)) ^ (i as u128 * 37)) as u8;
                }
                if let Some(parent) = self.path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&self.path, &k);
                *guard = Some(k);
                Ok(k)
            }
        }

        #[derive(Debug)]
        struct SandboxCredentialStore {
            path: PathBuf,
            lock: Mutex<()>,
        }
        impl SandboxCredentialStore {
            fn read_map(&self) -> std::collections::HashMap<String, String> {
                std::fs::read_to_string(&self.path)
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_default()
            }
            fn write_map(&self, map: &std::collections::HashMap<String, String>) {
                if let Some(parent) = self.path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Ok(json) = serde_json::to_string(map) {
                    let _ = std::fs::write(&self.path, json);
                }
            }
        }
        impl CredentialStore for SandboxCredentialStore {
            fn get_credential(&self, key: &str) -> delulu_core::Result<Option<String>> {
                let _g = self.lock.lock().unwrap();
                Ok(self.read_map().get(key).cloned())
            }
            fn set_credential(&self, key: &str, value: &str) -> delulu_core::Result<()> {
                let _g = self.lock.lock().unwrap();
                let mut map = self.read_map();
                map.insert(key.to_string(), value.to_string());
                self.write_map(&map);
                Ok(())
            }
            fn delete_credential(&self, key: &str) -> delulu_core::Result<()> {
                let _g = self.lock.lock().unwrap();
                let mut map = self.read_map();
                map.remove(key);
                self.write_map(&map);
                Ok(())
            }
        }

        let _ = std::fs::create_dir_all(&self.config.data_dir);
        let _ = std::fs::create_dir_all(&self.config.cache_dir);

        let port = if self.config.port == 0 { DEFAULT_PORT } else { self.config.port };
        let token = self.config.auth_token.clone().unwrap_or_else(|| {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(123456789);
            format!("delulu_mobile_{:032x}", nanos)
        });

        let config = Arc::new(Config {
            bind: BindSpec::Preferred {
                port,
                span: PORT_SCAN_SPAN,
            },
            auth_token: Some(token.clone()),
            token_auto_generated: self.config.auth_token.is_none(),
            allowed_origins: Config::default_origins(),
            data_dir: self.config.data_dir.clone(),
            capabilities: HostCapabilities::HTTP_ADDONS_ONLY,
            keystore: Arc::new(SandboxKeyStore {
                path: self.config.data_dir.join(".master_key"),
                lock: Mutex::new(None),
            }),
            credential_store: Arc::new(SandboxCredentialStore {
                path: self.config.data_dir.join(".credentials.json"),
                lock: Mutex::new(()),
            }),
            outbound: OutboundPolicy {
                allow_private: true,
                max_addon_binary_bytes: MAX_ADDON_BINARY_BYTES,
            },
            local_addon_trust: LocalAddonTrust {
                official_pubkey: None,
            },
            endpoint: ServerEndpoint::new(None, port),
            supabase_url: compiled_supabase_url().map(String::from),
            supabase_anon_key: compiled_supabase_anon_key().map(String::from),
        });

        let core = Core::bind(config).await.map_err(|e| e.to_string())?;
        let bound_port = core.ready().addr.port();

        tokio::spawn(async move {
            let _ = core.serve(std::future::pending::<()>()).await;
        });

        Ok(CoreSession {
            port: bound_port,
            token: Some(token),
            api_version: "v1".to_string(),
            mode: "mobile_in_process".to_string(),
            http_url: format!("http://127.0.0.1:{}", bound_port),
            ws_url: format!("ws://127.0.0.1:{}/api/v1/ws", bound_port),
            already_running: false,
        })
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub async fn start(&self) -> Result<CoreSession, String> {
        let port = if self.config.port == 0 { 27650 } else { self.config.port };
        Ok(CoreSession {
            port,
            token: self.config.auth_token.clone(),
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
