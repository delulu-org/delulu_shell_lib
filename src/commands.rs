use tauri::{AppHandle, Runtime, State};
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
pub async fn get_core_session(
    store: State<'_, RuntimeSessionStore>,
) -> Result<serde_json::Value, String> {
    let session = store.get().await.ok_or_else(|| "Core session is not initialized yet".to_string())?;
    Ok(serde_json::json!({
        "port": session.port,
        "api_version": session.api_version,
        "mode": session.mode,
        "already_running": session.already_running,
    }))
}
