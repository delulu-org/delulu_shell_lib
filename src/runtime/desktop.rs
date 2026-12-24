//! Desktop In-Process Core Runner
//!
//! Embeds `delulu_core::runtime::Core` directly inside the desktop shell process
//! on a background Tokio task, matching the mobile in-process architecture.

use std::path::PathBuf;
use std::sync::Arc;

use super::CoreSession;

const DEFAULT_KEYRING_SERVICE: &str = "Delulu";
const KEYRING_ACCOUNT: &str = "master_key";

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod keystore {
    use delulu_core::security::{CredentialStore, KeyStore};
    use delulu_core::{AppError, Result};
    use rand::RngCore;

    use super::{DEFAULT_KEYRING_SERVICE, KEYRING_ACCOUNT};

    #[derive(Debug, Clone)]
    pub struct OsKeyringStore {
        service: String,
        account: String,
    }

    impl OsKeyringStore {
        pub fn from_env() -> Self {
            let service = std::env::var("DELULU_KEYRING_SERVICE")
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| DEFAULT_KEYRING_SERVICE.to_string());

            Self {
                service,
                account: KEYRING_ACCOUNT.to_string(),
            }
        }

        fn entry(&self) -> Result<keyring::Entry> {
            keyring::Entry::new(&self.service, &self.account).map_err(|e| {
                AppError::Verification(format!(
                    "OS credential store entry '{}/{}' is unavailable: {e}",
                    self.service, self.account
                ))
            })
        }

        fn cred_entry(&self, key: &str) -> Result<keyring::Entry> {
            keyring::Entry::new(&self.service, key).map_err(|e| {
                AppError::Verification(format!(
                    "OS credential store entry '{}/{}' is unavailable: {e}",
                    self.service, key
                ))
            })
        }
    }

    impl KeyStore for OsKeyringStore {
        fn get_or_create_key(&self) -> Result<[u8; 32]> {
            let entry = self.entry()?;
            match entry.get_password() {
                Ok(hex_key) => {
                    let bytes = hex::decode(hex_key.trim()).map_err(|e| {
                        AppError::Verification(format!("Stored master key is invalid hex: {e}"))
                    })?;
                    let arr: [u8; 32] = bytes.try_into().map_err(|_| {
                        AppError::Verification("Stored master key has invalid length".to_string())
                    })?;
                    Ok(arr)
                }
                Err(keyring::Error::NoEntry) => {
                    let mut key = [0u8; 32];
                    rand::thread_rng().fill_bytes(&mut key);
                    entry.set_password(&hex::encode(key)).map_err(|e| {
                        AppError::Verification(format!("Failed to persist master key: {e}"))
                    })?;
                    Ok(key)
                }
                Err(e) => Err(AppError::Verification(format!(
                    "Failed to read master key from OS credential store: {e}"
                ))),
            }
        }
    }

    impl CredentialStore for OsKeyringStore {
        fn get_credential(&self, key: &str) -> Result<Option<String>> {
            let entry = self.cred_entry(key)?;
            match entry.get_password() {
                Ok(val) => Ok(Some(val)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(e) => Err(AppError::Verification(format!(
                    "Failed to read credential '{key}': {e}"
                ))),
            }
        }

        fn set_credential(&self, key: &str, value: &str) -> Result<()> {
            let entry = self.cred_entry(key)?;
            entry.set_password(value).map_err(|e| {
                AppError::Verification(format!("Failed to store credential '{key}': {e}"))
            })
        }

        fn delete_credential(&self, key: &str) -> Result<()> {
            let entry = self.cred_entry(key)?;
            match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(AppError::Verification(format!(
                    "Failed to delete credential '{key}': {e}"
                ))),
            }
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod keystore {
    use delulu_core::security::{CredentialStore, KeyStore};
    use delulu_core::{AppError, Result};

    #[derive(Debug, Clone)]
    pub struct OsKeyringStore;

    impl OsKeyringStore {
        pub fn from_env() -> Self {
            Self
        }
    }

    impl KeyStore for OsKeyringStore {
        fn get_or_create_key(&self) -> Result<[u8; 32]> {
            Err(AppError::Verification(
                "OS credential store is not supported on this platform".to_string(),
            ))
        }
    }

    impl CredentialStore for OsKeyringStore {
        fn get_credential(&self, _key: &str) -> Result<Option<String>> {
            Ok(None)
        }
        fn set_credential(&self, _key: &str, _value: &str) -> Result<()> {
            Ok(())
        }
        fn delete_credential(&self, _key: &str) -> Result<()> {
            Ok(())
        }
    }
}

fn non_empty_env(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn default_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local_app_data).join("Delulu");
        }
    }

    if let Some(proj_dirs) = directories::ProjectDirs::from("com", "Delulu", "Delulu") {
        proj_dirs.data_local_dir().to_path_buf()
    } else {
        PathBuf::from("delulu_data")
    }
}

pub struct DesktopInProcessRunner;

impl DesktopInProcessRunner {
    pub fn new() -> Self {
        Self
    }

    pub async fn start(&self) -> Result<CoreSession, String> {
        #[cfg(debug_assertions)]
        {
            if dotenvy::from_filename(".env.local").is_err() {
                if let Ok(exe) = std::env::current_exe() {
                    let mut curr = exe.parent();
                    while let Some(dir) = curr {
                        let candidate = dir.join(".env.local");
                        if candidate.is_file() {
                            let _ = dotenvy::from_path(&candidate);
                            break;
                        }
                        curr = dir.parent();
                    }
                }
            }
            let _ = dotenvy::dotenv();
        }

        use delulu_core::config::{
            compiled_supabase_anon_key, compiled_supabase_url, BindSpec, Config, HostCapabilities,
            LocalAddonTrust, ServerEndpoint, DEFAULT_PORT, PORT_SCAN_SPAN,
        };
        use delulu_core::net::{OutboundPolicy, MAX_ADDON_BINARY_BYTES};
        use delulu_core::runtime::Core;

        let data_dir = non_empty_env("DELULU_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(default_data_dir);

        let token = Config::generate_secure_token();
        let port: u16 = non_empty_env("DELULU_PORT")
            .and_then(|raw| raw.parse().ok())
            .unwrap_or(DEFAULT_PORT);

        let bind = if port == 0 {
            BindSpec::Ephemeral
        } else {
            BindSpec::Preferred {
                port,
                span: PORT_SCAN_SPAN,
            }
        };

        let os_store = Arc::new(keystore::OsKeyringStore::from_env());

        let config = Arc::new(Config {
            bind,
            auth_token: Some(token.clone()),
            token_auto_generated: true,
            allowed_origins: Config::default_origins(),
            data_dir,
            capabilities: HostCapabilities::ALL,
            keystore: os_store.clone(),
            credential_store: os_store,
            outbound: OutboundPolicy {
                allow_private: false,
                max_addon_binary_bytes: MAX_ADDON_BINARY_BYTES,
            },
            local_addon_trust: LocalAddonTrust {
                official_pubkey: non_empty_env("DELULU_OFFICIAL_PUBKEY"),
            },
            endpoint: ServerEndpoint::new(None, port),
            supabase_url: non_empty_env("DELULU_SUPABASE_URL")
                .or_else(|| non_empty_env("SUPABASE_URL"))
                .map(|u| u.trim_end_matches('/').to_string())
                .or_else(|| compiled_supabase_url().map(String::from)),
            supabase_anon_key: non_empty_env("DELULU_SUPABASE_ANON_KEY")
                .or_else(|| non_empty_env("SUPABASE_ANON_KEY"))
                .or_else(|| compiled_supabase_anon_key().map(String::from)),
        });

        let core = Core::bind(config)
            .await
            .map_err(|e| format!("Failed to bind in-process core: {e}"))?;
        let ready = core.ready().clone();
        let bound_port = ready.addr.port();
        let mode = ready.mode.as_str().to_string();

        tokio::spawn(async move {
            if let Err(e) = core.serve(std::future::pending::<()>()).await {
                tracing::error!("[runtime::desktop] In-process core exited with error: {e}");
            }
        });

        Ok(CoreSession {
            port: bound_port,
            token: Some(token),
            api_version: "v1".to_string(),
            mode,
            http_url: format!("http://127.0.0.1:{}", bound_port),
            ws_url: format!("ws://127.0.0.1:{}/api/v1/ws", bound_port),
            already_running: false,
        })
    }
}
