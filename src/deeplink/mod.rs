use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use url::Url;

pub const DELULU_SCHEME: &str = "delulu";
pub const DEEP_LINK_AUTH_EVENT: &str = "delulu://auth/callback";
pub const DEEP_LINK_ADDON_INSTALL_EVENT: &str = "delulu://addon/install";

/// How long a buffered auth callback stays valid before it is dropped. Matches
/// the core's PKCE attempt TTL (10 minutes), so a drained callback can never
/// carry a verifier the core has already expired.
const PENDING_AUTH_TTL_MS: u128 = 10 * 60 * 1000;
/// Upper bound on buffered callbacks: richer than one (covers multiple
/// providers/confirm links queued in a burst), small enough to be forgettable.
const PENDING_AUTH_MAX: usize = 4;

/// The webview-facing shape of an authentication callback. This is exactly the
/// JSON the `delulu://auth/callback` event carries, so a drained buffer entry
/// and a live event are processable through one code path in the webview.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthCallbackEventData {
    pub raw_url: String,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub token_hash: Option<String>,
    #[serde(default, rename = "type")]
    pub auth_type: Option<String>,
}

struct PendingAuthEntry {
    at_ms: u128,
    event: AuthCallbackEventData,
}

static PENDING_AUTH: OnceLock<Mutex<VecDeque<PendingAuthEntry>>> = OnceLock::new();

fn pending_slot() -> &'static Mutex<VecDeque<PendingAuthEntry>> {
    PENDING_AUTH.get_or_init(|| Mutex::new(VecDeque::new()))
}

fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default()
}

fn drop_expired(pending: &mut VecDeque<PendingAuthEntry>, now: u128) {
    while let Some(front) = pending.front() {
        if now.saturating_sub(front.at_ms) > PENDING_AUTH_TTL_MS {
            eprintln!(
                "[delulu_shell_lib::deeplink] Dropping expired buffered auth callback (older than {:?})",
                PENDING_AUTH_TTL_MS
            );
            pending.pop_front();
        } else {
            break;
        }
    }
}

/// Buffer an auth callback for later retrieval by the `take_pending_auth_callback`
/// command. This is the durability half of the deep-link contract: an event
/// emitted before the webview mounts (cold start, reload, listener unmount) is
/// silently dropped by Tauri's broadcast emit — the buffer is what makes the
/// callback survive until the webview is ready to ask for it.
fn buffer_auth_event(event: AuthCallbackEventData) {
    let now = now_ms();
    let mut deque = pending_slot().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    drop_expired(&mut deque, now);
    deque.push_back(PendingAuthEntry { at_ms: now, event });
    while deque.len() > PENDING_AUTH_MAX {
        deque.pop_front();
    }
}

/// Drain the oldest buffered auth callback, if any is still in its TTL window.
/// Returns `None` when the buffer is empty or every entry has expired.
pub fn take_pending_auth() -> Option<AuthCallbackEventData> {
    let now = now_ms();
    let mut deque = pending_slot().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    drop_expired(&mut deque, now);
    deque.pop_front().map(|entry| entry.event)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AddonInstallEventData {
    pub raw_url: String,
    pub manifest_url: String,
}

static PENDING_ADDON_INSTALL: OnceLock<Mutex<VecDeque<(u128, AddonInstallEventData)>>> = OnceLock::new();

fn pending_addon_slot() -> &'static Mutex<VecDeque<(u128, AddonInstallEventData)>> {
    PENDING_ADDON_INSTALL.get_or_init(|| Mutex::new(VecDeque::new()))
}

fn buffer_addon_install(event: AddonInstallEventData) {
    let now = now_ms();
    let mut deque = pending_addon_slot().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    while let Some((at_ms, _)) = deque.front() {
        if now.saturating_sub(*at_ms) > PENDING_AUTH_TTL_MS {
            deque.pop_front();
        } else {
            break;
        }
    }
    deque.push_back((now, event));
    while deque.len() > PENDING_AUTH_MAX {
        deque.pop_front();
    }
}

pub fn take_pending_addon_install() -> Option<AddonInstallEventData> {
    let now = now_ms();
    let mut deque = pending_addon_slot().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    while let Some((at_ms, _)) = deque.front() {
        if now.saturating_sub(*at_ms) > PENDING_AUTH_TTL_MS {
            deque.pop_front();
        } else {
            break;
        }
    }
    deque.pop_front().map(|(_, event)| event)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "payload")]
pub enum DeepLinkPayload {
    AuthCallback {
        raw_url: String,
        code: Option<String>,
        state: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        token_hash: Option<String>,
        #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
        auth_type: Option<String>,
    },
    AddonInstall {
        raw_url: String,
        manifest_url: String,
    },
    Unknown {
        raw_url: String,
    },
}

impl DeepLinkPayload {
    /// Parses any `delulu://...` URL into a structured payload
    pub fn parse(raw: &str) -> Self {
        let parsed = match Url::parse(raw) {
            Ok(u) => u,
            Err(_) => return Self::Unknown { raw_url: raw.to_string() },
        };

        if parsed.scheme() != DELULU_SCHEME {
            return Self::Unknown { raw_url: raw.to_string() };
        }

        // Host + Path resolution (handles both delulu://auth/callback and delulu:///auth/callback)
        let host = parsed.host_str().unwrap_or("");
        let path = parsed.path().trim_start_matches('/');
        let route = format!("{}/{}", host, path).trim_end_matches('/').to_string();

        if route == "auth/callback" || route == "/auth/callback" || route == "auth/confirm" || host == "auth" {
            let mut code = None;
            let mut state = None;
            let mut token_hash = None;
            let mut auth_type = None;

            for (k, v) in parsed.query_pairs() {
                if k == "code" {
                    code = Some(v.into_owned());
                } else if k == "state" {
                    state = Some(v.into_owned());
                } else if k == "token_hash" {
                    token_hash = Some(v.into_owned());
                } else if k == "type" {
                    auth_type = Some(v.into_owned());
                }
            }

            // Fallback: check hash fragment if query pairs were empty (e.g. #code=...&state=...)
            if code.is_none() && token_hash.is_none() {
                if let Some(fragment) = parsed.fragment() {
                    for part in fragment.split('&') {
                        if let Some((k, v)) = part.split_once('=') {
                            if k == "code" && code.is_none() {
                                code = Some(v.to_string());
                            } else if k == "state" && state.is_none() {
                                state = Some(v.to_string());
                            } else if k == "token_hash" && token_hash.is_none() {
                                token_hash = Some(v.to_string());
                            } else if k == "type" && auth_type.is_none() {
                                auth_type = Some(v.to_string());
                            }
                        }
                    }
                }
            }

            return Self::AuthCallback {
                raw_url: raw.to_string(),
                code,
                state,
                token_hash,
                auth_type,
            };
        }

        if route == "addon/install" {
            let manifest_url = parsed
                .query_pairs()
                .find(|(k, _)| k == "url" || k == "manifest_url")
                .map(|(_, v)| v.trim().to_string())
                .filter(|v| v.starts_with("https://") || v.starts_with("http://"));

            if let Some(manifest_url) = manifest_url {
                return Self::AddonInstall {
                    raw_url: raw.to_string(),
                    manifest_url,
                };
            }
        }

        Self::Unknown { raw_url: raw.to_string() }
    }
}

/// Pure-Rust deep-link ingestion: parses the incoming URL, buffers any auth
/// callback payload so cold/reloading listeners can drain it, and optionally
/// emits `DEEP_LINK_AUTH_EVENT` through the host event sink.
pub fn ingest_incoming_url(
    url_str: &str,
    events: Option<&dyn crate::events::ShellEventSink>,
) -> DeepLinkPayload {
    eprintln!("[delulu_shell_lib::deeplink] Ingesting incoming URL: {}", url_str);
    let payload = DeepLinkPayload::parse(url_str);
    eprintln!("[delulu_shell_lib::deeplink] Parsed deep-link payload: {:?}", payload);

    // Buffer + emit dedicated auth callback event if it's an auth payload
    if let DeepLinkPayload::AuthCallback { ref code, ref state, ref token_hash, ref auth_type, ref raw_url } = payload {
        let event = AuthCallbackEventData {
            raw_url: raw_url.clone(),
            code: code.clone(),
            state: state.clone(),
            token_hash: token_hash.clone(),
            auth_type: auth_type.clone(),
        };

        // Durability first: if the emit below lands with no listener mounted,
        // this buffer entry is what the webview drains once it is ready.
        buffer_auth_event(event.clone());
        eprintln!(
            "[delulu_shell_lib::deeplink] Buffered + emitting '{}' event (code={}, state={}, token_hash={})",
            DEEP_LINK_AUTH_EVENT,
            code.is_some(),
            state.is_some(),
            token_hash.is_some()
        );
        if let Some(sink) = events {
            sink.emit(
                DEEP_LINK_AUTH_EVENT,
                serde_json::to_value(&event).unwrap_or_default(),
            );
        }
    } else if let DeepLinkPayload::AddonInstall { ref raw_url, ref manifest_url } = payload {
        let event = AddonInstallEventData {
            raw_url: raw_url.clone(),
            manifest_url: manifest_url.clone(),
        };
        buffer_addon_install(event.clone());
        if let Some(sink) = events {
            sink.emit(
                DEEP_LINK_ADDON_INSTALL_EVENT,
                serde_json::to_value(&event).unwrap_or_default(),
            );
        }
    }

    payload
}

/// Dispatches a received deep-link URL on Tauri desktop:
/// 1. Brings the application window to the foreground.
/// 2. Delegates parsing, buffering, and event emission to `ingest_incoming_url`.
#[cfg(feature = "tauri")]
pub fn handle_incoming_url<R: tauri::Runtime>(app: &tauri::AppHandle<R>, url_str: &str) {
    use tauri::Manager;

    // Bring main window to the foreground (desktop only)
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }

    let sink = crate::TauriEventSink(app.clone());
    let _ = ingest_incoming_url(url_str, Some(&sink));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn drain_test_buffer() {
        while take_pending_auth().is_some() {}
    }

    #[test]
    fn test_auth_callback_parsing() {
        let url = "delulu://auth/callback?code=pkce_secret_auth_code_999&state=csrf_session_state_123";
        let parsed = DeepLinkPayload::parse(url);

        match parsed {
            DeepLinkPayload::AuthCallback { raw_url, code, state, .. } => {
                assert_eq!(raw_url, url);
                assert_eq!(code.as_deref(), Some("pkce_secret_auth_code_999"));
                assert_eq!(state.as_deref(), Some("csrf_session_state_123"));
            }
            other => panic!("Expected AuthCallback, got: {other:?}"),
        }
    }

    #[test]
    fn test_buffer_take_roundtrip() {
        let _guard = TEST_LOCK.lock().unwrap();
        drain_test_buffer();

        let event = AuthCallbackEventData {
            raw_url: "delulu://auth/callback?code=abc".into(),
            code: Some("abc".into()),
            state: None,
            token_hash: None,
            auth_type: None,
        };
        buffer_auth_event(event.clone());
        let drained = take_pending_auth().expect("buffered callback should drain");
        assert_eq!(drained, event);
    }

    #[test]
    fn test_buffer_is_fifo_and_drains_empty() {
        let _guard = TEST_LOCK.lock().unwrap();
        drain_test_buffer();

        let a = AuthCallbackEventData {
            raw_url: "delulu://auth/callback?code=a".into(),
            code: Some("a".into()),
            state: None,
            token_hash: None,
            auth_type: None,
        };
        let b = AuthCallbackEventData {
            raw_url: "delulu://auth/callback?code=b".into(),
            code: Some("b".into()),
            state: None,
            token_hash: None,
            auth_type: None,
        };
        buffer_auth_event(a.clone());
        buffer_auth_event(b.clone());
        assert_eq!(take_pending_auth(), Some(a));
        assert_eq!(take_pending_auth(), Some(b));
        assert_eq!(take_pending_auth(), None, "drained empty buffer");
    }

    #[test]
    fn test_auth_callback_triple_slash_variant() {
        let url = "delulu:///auth/callback?code=abc&state=xyz";
        let parsed = DeepLinkPayload::parse(url);

        match parsed {
            DeepLinkPayload::AuthCallback { code, state, .. } => {
                assert_eq!(code.as_deref(), Some("abc"));
                assert_eq!(state.as_deref(), Some("xyz"));
            }
            other => panic!("Expected AuthCallback, got: {other:?}"),
        }
    }

    #[test]
    fn test_invalid_scheme_fallback() {
        let url = "https://example.com/not-delulu";
        let parsed = DeepLinkPayload::parse(url);

        assert_eq!(parsed, DeepLinkPayload::Unknown { raw_url: url.to_string() });
    }

    #[test]
    fn test_non_auth_route_fallback() {
        let url = "delulu://random/route";
        let parsed = DeepLinkPayload::parse(url);

        assert_eq!(parsed, DeepLinkPayload::Unknown { raw_url: url.to_string() });

        let catalog_url = "delulu://catalog/add?url=https://example.com/catalog.json";
        assert_eq!(
            DeepLinkPayload::parse(catalog_url),
            DeepLinkPayload::Unknown { raw_url: catalog_url.to_string() }
        );
    }

    #[test]
    fn test_parses_addon_install_deep_link_and_buffers() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        while take_pending_addon_install().is_some() {}

        let url = "delulu://addon/install?url=https%3A%2F%2Fexample.com%2Fmanifest.json";
        let parsed = ingest_incoming_url(url, None);
        assert_eq!(
            parsed,
            DeepLinkPayload::AddonInstall {
                raw_url: url.to_string(),
                manifest_url: "https://example.com/manifest.json".to_string(),
            }
        );
        let drained = take_pending_addon_install().expect("buffered addon install");
        assert_eq!(drained.manifest_url, "https://example.com/manifest.json");
        assert!(take_pending_addon_install().is_none());
    }
}
