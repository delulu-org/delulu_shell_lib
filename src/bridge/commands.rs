use tauri::State;
use serde_json::Value;
use super::client::CoreBridge;

// ── Account (/api/v1/account, /api/v1/account/local, /api/v1/account/logout) ─

#[tauri::command]
pub async fn account_get(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.get_account().await
}

#[tauri::command]
pub async fn account_create_local(bridge: State<'_, CoreBridge>, display_name: Option<String>) -> Result<Value, String> {
    bridge.create_local_account(display_name).await
}

#[tauri::command]
pub async fn account_delete(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.delete_account().await
}

#[tauri::command]
pub async fn auth_logout(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.logout_account().await
}



// ── Cloud Authentication (/api/v1/auth/cloud/...) ────────────────────────────

#[tauri::command]
pub async fn auth_cloud_signup(bridge: State<'_, CoreBridge>, email: String, password: String) -> Result<Value, String> {
    bridge.cloud_signup(&email, &password).await
}

#[tauri::command]
pub async fn auth_cloud_login(bridge: State<'_, CoreBridge>, email: String, password: String) -> Result<Value, String> {
    bridge.cloud_login(&email, &password).await
}

#[tauri::command]
pub async fn auth_cloud_oauth_url(bridge: State<'_, CoreBridge>, provider: String) -> Result<Value, String> {
    bridge.cloud_oauth_url(&provider).await
}

#[tauri::command]
pub async fn auth_cloud_callback(
    bridge: State<'_, CoreBridge>,
    url: Option<String>,
    code: Option<String>,
    state: Option<String>,
    token_hash: Option<String>,
    auth_type: Option<String>,
) -> Result<Value, String> {
    bridge.cloud_callback(url, code, state, token_hash, auth_type).await
}

// ── Profiles (/api/v1/profiles, /api/v1/profiles/setup, /api/v1/profiles/{id})

#[tauri::command]
pub async fn profiles_list(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.list_profiles().await
}

#[tauri::command]
pub async fn profiles_create(bridge: State<'_, CoreBridge>, name: String, avatar_seed: Option<String>, pin: Option<String>) -> Result<Value, String> {
    bridge.create_profile(&name, avatar_seed, pin).await
}

#[tauri::command]
pub async fn profiles_setup(bridge: State<'_, CoreBridge>, name: String, avatar_seed: Option<String>, pin: Option<String>) -> Result<Value, String> {
    bridge.setup_local_onboarding(&name, avatar_seed, pin).await
}

#[tauri::command]
pub async fn profiles_select(bridge: State<'_, CoreBridge>, profile_id: String, pin: Option<String>) -> Result<Value, String> {
    bridge.select_profile(&profile_id, pin).await
}

#[tauri::command]
pub async fn profiles_update(
    bridge: State<'_, CoreBridge>,
    profile_id: String,
    name: Option<String>,
    avatar_seed: Option<String>,
    pin: Option<String>,
) -> Result<Value, String> {
    bridge.update_profile(&profile_id, name, avatar_seed, pin).await
}

#[tauri::command]
pub async fn profiles_delete(bridge: State<'_, CoreBridge>, profile_id: String, pin: Option<String>) -> Result<Value, String> {
    bridge.delete_profile(&profile_id, pin).await
}

#[tauri::command]
pub async fn profiles_set_pin(
    bridge: State<'_, CoreBridge>,
    profile_id: String,
    pin: Option<String>,
    current_pin: Option<String>,
) -> Result<Value, String> {
    bridge.set_pin(&profile_id, pin, current_pin).await
}

#[tauri::command]
pub async fn profiles_heartbeat(bridge: State<'_, CoreBridge>, profile_id: String) -> Result<Value, String> {
    bridge.heartbeat_profile(&profile_id).await
}

#[tauri::command]
pub async fn profiles_release(bridge: State<'_, CoreBridge>, profile_id: String) -> Result<Value, String> {
    bridge.release_profile(&profile_id).await
}

// ── Preferences (/api/v1/profile/preferences) ────────────────────────────────

#[tauri::command]
pub async fn preferences_get(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.get_preferences().await
}

#[tauri::command]
pub async fn preferences_update(bridge: State<'_, CoreBridge>, payload: Value) -> Result<Value, String> {
    bridge.update_preferences(payload).await
}

// ── Streams & Continue Watching (/api/v1/streams, /api/v1/continue-watching) ─

#[tauri::command]
pub async fn streams_resolve(bridge: State<'_, CoreBridge>, media_type: String, id: String) -> Result<Value, String> {
    bridge.resolve_streams(&media_type, &id).await
}

#[tauri::command]
pub async fn continue_watching_get(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.get_continue_watching().await
}

#[tauri::command]
pub async fn continue_watching_save(bridge: State<'_, CoreBridge>, payload: Value) -> Result<Value, String> {
    bridge.save_continue_watching(payload).await
}

#[tauri::command]
pub async fn continue_watching_delete(bridge: State<'_, CoreBridge>, media_type: String, tmdb_id: String) -> Result<Value, String> {
    bridge.delete_continue_watching(&media_type, &tmdb_id).await
}

// ── Addons (/api/v1/addons) ──────────────────────────────────────────────────

#[tauri::command]
pub async fn addons_list(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.list_installed_addons().await
}

#[tauri::command]
pub async fn addons_install(bridge: State<'_, CoreBridge>, manifest_url: String) -> Result<Value, String> {
    bridge.install_addon(&manifest_url).await
}

#[tauri::command]
pub async fn addons_custom_install(bridge: State<'_, CoreBridge>, manifest_url: String, force: Option<bool>) -> Result<Value, String> {
    bridge.custom_install_addon(&manifest_url, force).await
}

// ── Watchlist (/api/v1/watchlist) ────────────────────────────────────────────

#[tauri::command]
pub async fn watchlist_get(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.get_watchlist(None, None).await
}

#[tauri::command]
pub async fn watchlist_add(bridge: State<'_, CoreBridge>, media_type: String, tmdb_id: String) -> Result<Value, String> {
    bridge.add_to_watchlist(&media_type, &tmdb_id).await
}

#[tauri::command]
pub async fn watchlist_remove(bridge: State<'_, CoreBridge>, media_type: String, tmdb_id: String) -> Result<Value, String> {
    bridge.remove_from_watchlist(&media_type, &tmdb_id).await
}

#[tauri::command]
pub async fn watchlist_check(bridge: State<'_, CoreBridge>, media_type: String, tmdb_id: String) -> Result<Value, String> {
    bridge.check_watchlist(&media_type, &tmdb_id).await
}

// ── Favorites (/api/v1/favorites) ────────────────────────────────────────────

#[tauri::command]
pub async fn favorites_get(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.get_favorites(None, None).await
}

#[tauri::command]
pub async fn favorites_add(bridge: State<'_, CoreBridge>, media_type: String, tmdb_id: String) -> Result<Value, String> {
    bridge.add_to_favorites(&media_type, &tmdb_id).await
}

#[tauri::command]
pub async fn favorites_remove(bridge: State<'_, CoreBridge>, media_type: String, tmdb_id: String) -> Result<Value, String> {
    bridge.remove_from_favorites(&media_type, &tmdb_id).await
}

#[tauri::command]
pub async fn favorites_check(bridge: State<'_, CoreBridge>, media_type: String, tmdb_id: String) -> Result<Value, String> {
    bridge.check_favorites(&media_type, &tmdb_id).await
}

// ── Watched History (/api/v1/watched) ────────────────────────────────────────

#[tauri::command]
pub async fn watched_get_history(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.get_watched_history().await
}

#[tauri::command]
pub async fn watched_mark(bridge: State<'_, CoreBridge>, payload: Value) -> Result<Value, String> {
    bridge.mark_watched(payload).await
}

#[tauri::command]
pub async fn watched_remove(bridge: State<'_, CoreBridge>, media_type: String, tmdb_id: String) -> Result<Value, String> {
    bridge.remove_watched(&media_type, &tmdb_id).await
}

#[tauri::command]
pub async fn library_get_status(bridge: State<'_, CoreBridge>, media_type: String, tmdb_id: String) -> Result<Value, String> {
    bridge.get_library_status(&media_type, &tmdb_id).await
}

#[tauri::command]
pub async fn library_get_ids(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.get_library_ids().await
}

#[tauri::command]
pub async fn meta_status_get(bridge: State<'_, CoreBridge>, media_type: String, tmdb_id: String) -> Result<Value, String> {
    bridge.get_meta_status(&media_type, &tmdb_id).await
}

#[tauri::command]
pub async fn meta_status_get_batch(bridge: State<'_, CoreBridge>, keys: Vec<String>) -> Result<Value, String> {
    bridge.get_batch_meta_status(keys).await
}

#[tauri::command]
pub async fn watched_mutate(bridge: State<'_, CoreBridge>, payload: Value) -> Result<Value, String> {
    bridge.mutate_watched(payload).await
}

async fn hydrate_items_array(items: Vec<Value>) -> Vec<crate::engine::models::MediaCard> {
    let mut pairs = Vec::new();
    for it in items {
        if let (Some(media_type), Some(tmdb_id)) = (
            it.get("media_type").and_then(|m| m.as_str()),
            it.get("tmdb_id").and_then(|id| id.as_u64()),
        ) {
            pairs.push((media_type.to_string(), tmdb_id));
        }
    }

    let futures = pairs.into_iter().map(|(media_type, tmdb_id)| async move {
        match crate::engine::commands::get_media_card(media_type.clone(), tmdb_id).await {
            Ok(card) => Some(card),
            Err(e) => {
                eprintln!("[Library] Card hydration failed for {}:{}: {}", media_type, tmdb_id, e);
                None
            }
        }
    });

    futures_util::future::join_all(futures).await.into_iter().flatten().collect()
}

async fn hydrate_library_cards(raw: Value) -> Result<Vec<crate::engine::models::MediaCard>, String> {
    let items = raw.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    Ok(hydrate_items_array(items).await)
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct UnifiedLibraryCards {
    pub watchlist: Vec<crate::engine::models::MediaCard>,
    pub favorites: Vec<crate::engine::models::MediaCard>,
}

#[tauri::command]
pub async fn library_get_all_cards(
    bridge: State<'_, CoreBridge>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<UnifiedLibraryCards, String> {
    let raw = bridge.get_unified_library(limit, offset).await?;
    let wl_items = raw.get("watchlist").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let fav_items = raw.get("favorites").and_then(|v| v.as_array()).cloned().unwrap_or_default();

    let (watchlist, favorites) = tokio::join!(
        hydrate_items_array(wl_items),
        hydrate_items_array(fav_items),
    );

    Ok(UnifiedLibraryCards {
        watchlist,
        favorites,
    })
}

#[tauri::command]
pub async fn library_get_watchlist_cards(
    bridge: State<'_, CoreBridge>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<Vec<crate::engine::models::MediaCard>, String> {
    let raw = bridge.get_watchlist(limit, offset).await?;
    hydrate_library_cards(raw).await
}

#[tauri::command]
pub async fn library_get_favorites_cards(
    bridge: State<'_, CoreBridge>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<Vec<crate::engine::models::MediaCard>, String> {
    let raw = bridge.get_favorites(limit, offset).await?;
    hydrate_library_cards(raw).await
}





