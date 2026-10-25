use tauri::State;
use serde_json::Value;
use super::client::CoreBridge;

#[tauri::command]
pub async fn core_get_device_identity(
    bridge: State<'_, CoreBridge>,
) -> Result<Value, String> {
    bridge.get_device_identity().await
}

#[tauri::command]
pub async fn core_update_device_label(
    bridge: State<'_, CoreBridge>,
    label: String,
) -> Result<Value, String> {
    bridge.update_device_label(&label).await
}

#[tauri::command]
pub async fn core_get_account(
    bridge: State<'_, CoreBridge>,
) -> Result<Value, String> {
    bridge.get_account().await
}

#[tauri::command]
pub async fn core_create_local_account(
    bridge: State<'_, CoreBridge>,
    display_name: Option<String>,
) -> Result<Value, String> {
    bridge.create_local_account(display_name).await
}

#[tauri::command]
pub async fn core_cloud_signup(
    bridge: State<'_, CoreBridge>,
    email: String,
    password: String,
) -> Result<Value, String> {
    bridge.cloud_signup(&email, &password).await
}

#[tauri::command]
pub async fn core_cloud_login(
    bridge: State<'_, CoreBridge>,
    email: String,
    password: String,
) -> Result<Value, String> {
    bridge.cloud_login(&email, &password).await
}

#[tauri::command]
pub async fn core_cloud_oauth_url(
    bridge: State<'_, CoreBridge>,
    provider: String,
) -> Result<Value, String> {
    bridge.cloud_oauth_url(&provider).await
}

#[tauri::command]
pub async fn core_cloud_callback(
    bridge: State<'_, CoreBridge>,
    url: Option<String>,
    code: Option<String>,
    state: Option<String>,
) -> Result<Value, String> {
    bridge.cloud_callback(url, code, state).await
}

#[tauri::command]
pub async fn core_switch_account(
    bridge: State<'_, CoreBridge>,
    account_id: String,
) -> Result<Value, String> {
    bridge.switch_account(&account_id).await
}

#[tauri::command]
pub async fn core_list_accounts(
    bridge: State<'_, CoreBridge>,
) -> Result<Value, String> {
    bridge.list_accounts().await
}

#[tauri::command]
pub async fn core_delete_account(
    bridge: State<'_, CoreBridge>,
) -> Result<Value, String> {
    bridge.delete_account().await
}

#[tauri::command]
pub async fn core_logout_account(
    bridge: State<'_, CoreBridge>,
) -> Result<Value, String> {
    bridge.logout_account().await
}

#[tauri::command]
pub async fn core_list_profiles(
    bridge: State<'_, CoreBridge>,
) -> Result<Value, String> {
    bridge.list_profiles().await
}

#[tauri::command]
pub async fn core_create_profile(
    bridge: State<'_, CoreBridge>,
    name: String,
    avatar_seed: Option<String>,
    pin: Option<String>,
) -> Result<Value, String> {
    bridge.create_profile(&name, avatar_seed, pin).await
}

#[tauri::command]
pub async fn core_setup_local_onboarding(
    bridge: State<'_, CoreBridge>,
    name: String,
    avatar_seed: Option<String>,
    pin: Option<String>,
) -> Result<Value, String> {
    bridge.setup_local_onboarding(&name, avatar_seed, pin).await
}

#[tauri::command]
pub async fn core_select_profile(
    bridge: State<'_, CoreBridge>,
    profile_id: String,
    pin: Option<String>,
) -> Result<Value, String> {
    bridge.select_profile(&profile_id, pin).await
}

#[tauri::command]
pub async fn core_update_profile(
    bridge: State<'_, CoreBridge>,
    profile_id: String,
    name: Option<String>,
    avatar_seed: Option<String>,
) -> Result<Value, String> {
    bridge.update_profile(&profile_id, name, avatar_seed).await
}

#[tauri::command]
pub async fn core_delete_profile(
    bridge: State<'_, CoreBridge>,
    profile_id: String,
    pin: Option<String>,
) -> Result<Value, String> {
    bridge.delete_profile(&profile_id, pin).await
}

#[tauri::command]
pub async fn core_set_pin(
    bridge: State<'_, CoreBridge>,
    profile_id: String,
    pin: Option<String>,
) -> Result<Value, String> {
    bridge.set_pin(&profile_id, pin).await
}

#[tauri::command]
pub async fn core_heartbeat_profile(
    bridge: State<'_, CoreBridge>,
    profile_id: String,
) -> Result<Value, String> {
    bridge.heartbeat_profile(&profile_id).await
}

#[tauri::command]
pub async fn core_release_profile(
    bridge: State<'_, CoreBridge>,
    profile_id: String,
) -> Result<Value, String> {
    bridge.release_profile(&profile_id).await
}

#[tauri::command]
pub async fn core_resolve_streams(
    bridge: State<'_, CoreBridge>,
    media_type: String,
    id: String,
) -> Result<Value, String> {
    bridge.resolve_streams(&media_type, &id).await
}

#[tauri::command]
pub async fn core_get_continue_watching(
    bridge: State<'_, CoreBridge>,
) -> Result<Value, String> {
    bridge.get_continue_watching().await
}

#[tauri::command]
pub async fn core_save_continue_watching(
    bridge: State<'_, CoreBridge>,
    payload: Value,
) -> Result<Value, String> {
    bridge.save_continue_watching(payload).await
}

#[tauri::command]
pub async fn core_list_installed_addons(
    bridge: State<'_, CoreBridge>,
) -> Result<Value, String> {
    bridge.list_installed_addons().await
}

#[tauri::command]
pub async fn core_install_addon(
    bridge: State<'_, CoreBridge>,
    manifest_url: String,
) -> Result<Value, String> {
    bridge.install_addon(&manifest_url).await
}
