use tauri::{AppHandle, Emitter, Runtime, State, WebviewWindow};
use crate::deeplink::{self, DeepLinkPayload};
use crate::runtime::RuntimeSessionStore;

#[tauri::command]
pub async fn parse_deep_link(url: String) -> Result<DeepLinkPayload, String> {
    Ok(DeepLinkPayload::parse(&url))
}

#[tauri::command]
pub async fn trigger_deep_link<R: Runtime>(app: AppHandle<R>, url: String) -> Result<(), String> {
    deeplink::handle_incoming_url(&app, &url);
    Ok(())
}

/// Drain the oldest buffered auth-callback payload, if any.
///
/// The webview calls this on boot (cold-start deep links arrive before any
/// page mounts) and in combination with the live `delulu://auth/callback`
/// event listener — the event is the fast path, this is the durability path.
/// Returns `null` when no buffered callback is pending.
#[tauri::command]
pub async fn take_pending_auth_callback() -> Result<Option<deeplink::AuthCallbackEventData>, String> {
    Ok(deeplink::take_pending_auth())
}

#[tauri::command]
pub async fn take_pending_addon_install() -> Result<Option<deeplink::AddonInstallEventData>, String> {
    Ok(deeplink::take_pending_addon_install())
}

static HEALTH_CLIENT: std::sync::LazyLock<reqwest::Client> = std::sync::LazyLock::new(|| {
    reqwest::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_millis(800))
        .build()
        .unwrap_or_default()
});

#[tauri::command]
pub async fn get_core_session(
    store: State<'_, RuntimeSessionStore>,
) -> Result<serde_json::Value, String> {
    let session = match store.get().await {
        Some(s) => Some(s),
        None => store.wait_session(std::time::Duration::from_millis(1500)).await,
    };

    match session {
        Some(s) => {
            let health_url = format!("{}/api/v1/health", s.http_url);
            let is_online = HEALTH_CLIENT
                .get(&health_url)
                .send()
                .await
                .map(|r| r.status().is_success())
                .unwrap_or(false);

            Ok(serde_json::json!({
                "port": s.port,
                "token": null,
                "api_version": s.api_version,
                "mode": s.mode,
                "http_url": s.http_url,
                "ws_url": s.ws_url,
                "already_running": s.already_running,
                "is_online": is_online,
            }))
        }
        None => {
            let default_port = crate::runtime::DEFAULT_CORE_PORT;
            let default_url = format!("http://127.0.0.1:{}", default_port);
            let health_url = format!("{}/api/v1/health", default_url);
            let is_online = HEALTH_CLIENT
                .get(&health_url)
                .send()
                .await
                .map(|r| r.status().is_success())
                .unwrap_or(false);

            Ok(serde_json::json!({
                "port": default_port,
                "token": null,
                "api_version": "v1",
                "mode": "standalone",
                "http_url": default_url,
                "ws_url": format!("ws://127.0.0.1:{}/api/v1/ws", default_port),
                "already_running": is_online,
                "is_online": is_online,
            }))
        }
    }
}

#[cfg(target_os = "windows")]
pub fn set_corner_preference<R: Runtime>(window: &WebviewWindow<R>, is_fullscreen: bool) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND,
    };

    if let Ok(hwnd) = window.hwnd() {
        let pref: i32 = if is_fullscreen {
            DWMWCP_DONOTROUND
        } else {
            DWMWCP_ROUND
        };

        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd.0 as *mut std::ffi::c_void,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &pref as *const i32 as *const std::ffi::c_void,
                std::mem::size_of::<i32>() as u32,
            );
        }
    }
}

#[tauri::command]
pub fn app_toggle_fullscreen<R: Runtime>(window: WebviewWindow<R>) -> Result<bool, String> {
    let current = window.is_fullscreen().map_err(|e| e.to_string())?;
    let next = !current;
    window.set_fullscreen(next).map_err(|e| e.to_string())?;

    #[cfg(target_os = "windows")]
    set_corner_preference(&window, next);

    let _ = window.emit("window-fullscreen-changed", next);
    Ok(next)
}

#[tauri::command]
pub fn app_is_fullscreen<R: Runtime>(window: WebviewWindow<R>) -> Result<bool, String> {
    window.is_fullscreen().map_err(|e| e.to_string())
}

