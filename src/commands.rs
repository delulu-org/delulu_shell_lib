use tauri::{AppHandle, Runtime, State};
use crate::deeplink::{self, DeepLinkPayload};
use crate::runtime::{CoreSession, RuntimeSessionStore};

#[tauri::command]
pub async fn parse_deep_link(url: String) -> Result<DeepLinkPayload, String> {
    Ok(DeepLinkPayload::parse(&url))
}

#[tauri::command]
pub async fn trigger_deep_link<R: Runtime>(app: AppHandle<R>, url: String) -> Result<(), String> {
    deeplink::handle_incoming_url(&app, &url);
    Ok(())
}

#[tauri::command]
pub async fn get_core_session(
    store: State<'_, RuntimeSessionStore>,
) -> Result<CoreSession, String> {
    store.get().await.ok_or_else(|| "Core session is not initialized yet".to_string())
}
