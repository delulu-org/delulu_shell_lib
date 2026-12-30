use std::sync::Arc;
use tauri::State;
use tauri::ipc::Channel;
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
pub async fn profiles_release(bridge: State<'_, CoreBridge>, profile_id: String) -> Result<Value, String> {
    bridge.release_profile(&profile_id).await
}

// ── Preferences (/api/v1/profile/preferences) ────────────────────────────────

fn sync_discord_preference(presence: &crate::presence::DiscordPresenceManager, value: &Value) {
    let enabled = value
        .get("show_discord_activity")
        .and_then(|v| v.as_bool())
        .or_else(|| {
            value
                .get("preferences")
                .and_then(|p| p.get("show_discord_activity"))
                .and_then(|v| v.as_bool())
        });
    if let Some(on) = enabled {
        presence.set_enabled(on);
    }
}

#[tauri::command]
pub async fn preferences_get(
    bridge: State<'_, CoreBridge>,
    presence: State<'_, std::sync::Arc<crate::presence::DiscordPresenceManager>>,
) -> Result<Value, String> {
    let res = bridge.get_preferences().await?;
    sync_discord_preference(&presence, &res);
    Ok(res)
}

#[tauri::command]
pub async fn preferences_update(
    bridge: State<'_, CoreBridge>,
    presence: State<'_, std::sync::Arc<crate::presence::DiscordPresenceManager>>,
    payload: Value,
) -> Result<Value, String> {
    let res = bridge.update_preferences(payload.clone()).await?;
    sync_discord_preference(&presence, &res);
    sync_discord_preference(&presence, &payload);
    Ok(res)
}

// ── Engine Settings (/api/v1/engine/settings) ───────────────────────────────

#[tauri::command]
pub async fn engine_settings_get(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.get_engine_settings().await
}

#[tauri::command]
pub async fn engine_settings_update(bridge: State<'_, CoreBridge>, payload: Value) -> Result<Value, String> {
    bridge.update_engine_settings(payload).await
}

#[tauri::command]
pub async fn engine_cache_clear(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.clear_engine_cache().await
}

// ── Live Torrent Telemetry (/api/v1/ws) ─────────────────────────────────────

#[tauri::command]
pub async fn torrent_stats_subscribe(
    bridge: State<'_, CoreBridge>,
    info_hash: String,
    on_event: Channel<Value>,
) -> Result<(), String> {
    bridge.subscribe_torrent_stats(&info_hash, Arc::new(move |val| {
        let _ = on_event.send(val);
    })).await
}

#[tauri::command]
pub async fn torrent_stats_unsubscribe(bridge: State<'_, CoreBridge>) -> Result<(), String> {
    bridge.unsubscribe_torrent_stats().await;
    Ok(())
}

// ── Streams & Continue Watching (/api/v1/streams, /api/v1/continue-watching) ─

#[tauri::command]
pub async fn streams_resolve(
    bridge: State<'_, CoreBridge>,
    media_type: String,
    id: String,
    season: Option<u32>,
    episode: Option<u32>,
    on_event: Channel<Value>,
) -> Result<Value, String> {
    bridge.resolve_streams(&media_type, &id, season, episode, Some(Arc::new(move |val| {
        let _ = on_event.send(val);
    }))).await
}

#[tauri::command]
pub async fn subtitles_resolve(
    bridge: State<'_, CoreBridge>,
    media_type: String,
    id: String,
    season: Option<u32>,
    episode: Option<u32>,
    on_event: Channel<Value>,
) -> Result<Value, String> {
    bridge.resolve_subtitles(&media_type, &id, season, episode, Some(Arc::new(move |val| {
        let _ = on_event.send(val);
    }))).await
}

#[tauri::command]
pub async fn continue_watching_get(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.get_continue_watching().await
}

#[tauri::command]
pub async fn continue_watching_get_item(
    bridge: State<'_, CoreBridge>,
    media_type: String,
    tmdb_id: String,
    season: Option<i32>,
    episode: Option<i32>,
) -> Result<Option<Value>, String> {
    bridge.get_continue_watching_item(&media_type, &tmdb_id, season, episode).await
}

#[tauri::command]
pub async fn continue_watching_save(bridge: State<'_, CoreBridge>, payload: Value) -> Result<Value, String> {
    bridge.save_continue_watching(payload).await
}

#[tauri::command]
pub async fn continue_watching_delete(
    bridge: State<'_, CoreBridge>,
    media_type: String,
    tmdb_id: String,
    season: Option<i32>,
    episode: Option<i32>,
) -> Result<Value, String> {
    bridge.delete_continue_watching(&media_type, &tmdb_id, season, episode).await
}

// ── Catalog (/api/v1/catalog) ───────────────────────────────────────────────

#[tauri::command]
pub async fn catalog_get(
    bridge: State<'_, CoreBridge>,
    addon_type: Option<String>,
    q: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<Value, String> {
    bridge
        .get_catalog(addon_type.as_deref(), q.as_deref(), limit, offset)
        .await
}

#[tauri::command]
pub async fn catalog_refresh(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.refresh_catalog().await
}

#[tauri::command]
pub async fn catalog_sources_list(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.list_catalog_sources().await
}

#[tauri::command]
pub async fn catalog_source_add(bridge: State<'_, CoreBridge>, url: String) -> Result<Value, String> {
    bridge.add_catalog_source(&url).await
}

#[tauri::command]
pub async fn catalog_source_remove(bridge: State<'_, CoreBridge>, url: String) -> Result<Value, String> {
    bridge.remove_catalog_source(&url).await
}

// ── Addons (/api/v1/addons) ──────────────────────────────────────────────────

#[tauri::command]
pub async fn addons_list(
    bridge: State<'_, CoreBridge>,
    addon_type: Option<String>,
    q: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<Value, String> {
    bridge
        .list_installed_addons(addon_type.as_deref(), q.as_deref(), limit, offset)
        .await
}

#[tauri::command]
pub async fn addons_install(bridge: State<'_, CoreBridge>, addon_type: String, addon_id: String) -> Result<Value, String> {
    bridge.install_addon(&addon_type, &addon_id).await
}

#[tauri::command]
pub async fn addons_custom_install(bridge: State<'_, CoreBridge>, manifest_url: String, force: Option<bool>) -> Result<Value, String> {
    bridge.custom_install_addon(&manifest_url, force).await
}

#[tauri::command]
pub async fn addons_update_state(bridge: State<'_, CoreBridge>, addon_type: String, addon_id: String, is_enabled: bool) -> Result<Value, String> {
    bridge.update_addon_state(&addon_type, &addon_id, is_enabled).await
}

#[tauri::command]
pub async fn addons_uninstall(bridge: State<'_, CoreBridge>, addon_type: String, addon_id: String) -> Result<Value, String> {
    bridge.uninstall_addon(&addon_type, &addon_id).await
}

#[tauri::command]
pub async fn addons_get_health(bridge: State<'_, CoreBridge>, addon_type: String, addon_id: String) -> Result<Value, String> {
    bridge.get_addon_health(&addon_type, &addon_id).await
}

#[tauri::command]
pub async fn addons_set_api_key(bridge: State<'_, CoreBridge>, addon_type: String, addon_id: String, api_key: String) -> Result<Value, String> {
    bridge.set_addon_api_key(&addon_type, &addon_id, &api_key).await
}

#[tauri::command]
pub async fn addons_delete_api_key(bridge: State<'_, CoreBridge>, addon_type: String, addon_id: String) -> Result<Value, String> {
    bridge.delete_addon_api_key(&addon_type, &addon_id).await
}

#[tauri::command]
pub async fn addons_verify_api_key(bridge: State<'_, CoreBridge>, addon_type: String, addon_id: String, api_key: String) -> Result<Value, String> {
    bridge.verify_addon_api_key(&addon_type, &addon_id, &api_key).await
}

#[tauri::command]
pub async fn addons_update_state_by_uid(bridge: State<'_, CoreBridge>, uid: String, is_enabled: bool) -> Result<Value, String> {
    bridge.update_addon_state_by_uid(&uid, is_enabled).await
}

#[tauri::command]
pub async fn addons_uninstall_by_uid(bridge: State<'_, CoreBridge>, uid: String) -> Result<Value, String> {
    bridge.uninstall_addon_by_uid(&uid).await
}

#[tauri::command]
pub async fn addons_get_health_by_uid(bridge: State<'_, CoreBridge>, uid: String) -> Result<Value, String> {
    bridge.get_addon_health_by_uid(&uid).await
}

#[tauri::command]
pub async fn addons_set_api_key_by_uid(bridge: State<'_, CoreBridge>, uid: String, api_key: String) -> Result<Value, String> {
    bridge.set_addon_api_key_by_uid(&uid, &api_key).await
}

#[tauri::command]
pub async fn addons_delete_api_key_by_uid(bridge: State<'_, CoreBridge>, uid: String) -> Result<Value, String> {
    bridge.delete_addon_api_key_by_uid(&uid).await
}

#[tauri::command]
pub async fn addons_verify_api_key_by_uid(bridge: State<'_, CoreBridge>, uid: String, api_key: String) -> Result<Value, String> {
    bridge.verify_addon_api_key_by_uid(&uid, &api_key).await
}

#[tauri::command]
pub async fn addons_check_updates(bridge: State<'_, CoreBridge>) -> Result<Value, String> {
    bridge.check_addon_updates().await
}

#[tauri::command]
pub async fn addons_check_update_by_uid(bridge: State<'_, CoreBridge>, uid: String) -> Result<Value, String> {
    bridge.check_addon_update_by_uid(&uid).await
}

#[tauri::command]
pub async fn addons_update_by_uid(bridge: State<'_, CoreBridge>, uid: String) -> Result<Value, String> {
    bridge.update_addon_by_uid(&uid).await
}

// ── Watchlist (/api/v1/watchlist) ────────────────────────────────────────────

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

#[tauri::command]
pub async fn watched_dismiss_up_next(bridge: State<'_, CoreBridge>, media_type: String, tmdb_id: String) -> Result<Value, String> {
    bridge.dismiss_up_next(&media_type, &tmdb_id).await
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

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct UnifiedLibraryCards {
    pub watchlist: Vec<crate::engine::models::MediaCard>,
    pub favorites: Vec<crate::engine::models::MediaCard>,
    pub watched: Vec<crate::engine::models::MediaCard>,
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
    let wt_items = raw.get("watched").and_then(|v| v.as_array()).cloned().unwrap_or_default();

    let (watchlist, favorites, watched) = tokio::join!(
        hydrate_items_array(wl_items),
        hydrate_items_array(fav_items),
        hydrate_items_array(wt_items),
    );

    Ok(UnifiedLibraryCards {
        watchlist,
        favorites,
        watched,
    })
}

// ── Meta Slices (/api/v1/meta/ratings) ──────────────────────────────────────

#[tauri::command]
pub async fn meta_get_ratings(
    bridge: State<'_, CoreBridge>,
    items: Vec<Value>,
) -> Result<Value, String> {
    bridge.get_meta_ratings(items).await
}

#[tauri::command]
pub async fn trailer_resolve(
    bridge: State<'_, CoreBridge>,
    video_ids: Vec<String>,
) -> Result<Value, String> {
    bridge.resolve_trailers(video_ids).await
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentVersions {
    pub core_version: Option<String>,
    pub shell_version: String,
}

#[tauri::command]
pub async fn get_component_versions(
    bridge: State<'_, CoreBridge>,
) -> Result<ComponentVersions, String> {
    let core_version = bridge
        .get_health()
        .await
        .ok()
        .and_then(|v| v.get("version").and_then(|s| s.as_str()).map(str::to_string));

    Ok(ComponentVersions {
        core_version,
        shell_version: env!("CARGO_PKG_VERSION").to_string(),
    })
}





