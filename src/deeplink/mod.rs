use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use url::Url;

pub const DELULU_SCHEME: &str = "delulu";
pub const DEEP_LINK_AUTH_EVENT: &str = "delulu://auth/callback";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "payload")]
pub enum DeepLinkPayload {
    AuthCallback {
        raw_url: String,
        code: Option<String>,
        state: Option<String>,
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

        if route == "auth/callback" || route == "/auth/callback" || host == "auth" {
            let mut code = None;
            let mut state = None;

            for (k, v) in parsed.query_pairs() {
                if k == "code" {
                    code = Some(v.into_owned());
                } else if k == "state" {
                    state = Some(v.into_owned());
                }
            }

            return Self::AuthCallback {
                raw_url: raw.to_string(),
                code,
                state,
            };
        }

        Self::Unknown { raw_url: raw.to_string() }
    }
}

/// Dispatches a received deep-link URL:
/// 1. Brings the application window to the foreground.
/// 2. Emits the parsed event to the webview UI.
pub fn handle_incoming_url<R: Runtime>(app: &AppHandle<R>, url_str: &str) {
    let payload = DeepLinkPayload::parse(url_str);

    // Bring main window to the foreground
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }

    // Emit dedicated auth callback event if it's an auth payload
    if let DeepLinkPayload::AuthCallback { ref code, ref state, ref raw_url } = payload {
        let _ = app.emit(DEEP_LINK_AUTH_EVENT, serde_json::json!({
            "raw_url": raw_url,
            "code": code,
            "state": state,
        }));
    }
}

/// Setup deep-link listener on application startup
pub fn setup_deep_link<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    {
        use tauri_plugin_deep_link::DeepLinkExt;
        let _ = app.deep_link().register(DELULU_SCHEME);

        let handle = app.clone();
        app.deep_link().on_open_url(move |event| {
            for url in event.urls() {
                handle_incoming_url(&handle, url.as_str());
            }
        });
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = app;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auth_callback_parsing() {
        let url = "delulu://auth/callback?code=pkce_secret_auth_code_999&state=csrf_session_state_123";
        let parsed = DeepLinkPayload::parse(url);

        match parsed {
            DeepLinkPayload::AuthCallback { raw_url, code, state } => {
                assert_eq!(raw_url, url);
                assert_eq!(code.as_deref(), Some("pkce_secret_auth_code_999"));
                assert_eq!(state.as_deref(), Some("csrf_session_state_123"));
            }
            other => panic!("Expected AuthCallback, got: {other:?}"),
        }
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
    }
}
