pub mod bridge;
#[cfg(feature = "tauri")]
pub mod commands;
pub mod deeplink;
pub mod engine;
pub mod events;
#[cfg(target_os = "android")]
pub mod mobile_jni;
pub mod player;
pub mod presence;
pub mod runtime;

pub use bridge::CoreBridge;
#[cfg(feature = "tauri")]
pub use commands::*;
pub use runtime::{CoreSession, RuntimeSessionStore};

/// Tauri host adapter forwarding `ShellEventSink` events to `AppHandle::emit`.
#[cfg(feature = "tauri")]
pub struct TauriEventSink<R: tauri::Runtime>(pub tauri::AppHandle<R>);

#[cfg(feature = "tauri")]
impl<R: tauri::Runtime> events::ShellEventSink for TauriEventSink<R> {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        use tauri::Emitter;
        let _ = self.0.emit(event, payload);
    }
}

/// Primary invoke handler (single canonical surface: clean REST-aligned command names)
#[cfg(feature = "tauri")]
pub fn invoke_handler<R: tauri::Runtime>() -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        // ── Clean REST-aligned Core Commands ─────────────────────────────
        bridge::commands::account_get,
        bridge::commands::account_create_local,
        bridge::commands::auth_logout,
        bridge::commands::auth_cloud_signup,
        bridge::commands::auth_cloud_login,
        bridge::commands::auth_cloud_oauth_url,
        bridge::commands::auth_cloud_callback,
        bridge::commands::profiles_list,
        bridge::commands::profiles_create,
        bridge::commands::profiles_setup,
        bridge::commands::profiles_select,
        bridge::commands::profiles_update,
        bridge::commands::profiles_delete,
        bridge::commands::profiles_set_pin,
        bridge::commands::profiles_release,
        bridge::commands::preferences_get,
        bridge::commands::preferences_update,
        bridge::commands::engine_settings_get,
        bridge::commands::engine_settings_update,
        bridge::commands::engine_cache_clear,
        bridge::commands::torrent_stats_subscribe,
        bridge::commands::torrent_stats_unsubscribe,
        bridge::commands::streams_resolve,
        bridge::commands::subtitles_resolve,
        bridge::commands::continue_watching_get,
        bridge::commands::continue_watching_get_item,
        bridge::commands::continue_watching_save,
        bridge::commands::continue_watching_delete,
        bridge::commands::catalog_get,
        bridge::commands::catalog_refresh,
        bridge::commands::catalog_sources_list,
        bridge::commands::catalog_source_add,
        bridge::commands::catalog_source_remove,
        bridge::commands::addons_list,
        bridge::commands::addons_install,
        bridge::commands::addons_custom_install,
        bridge::commands::addons_update_state,
        bridge::commands::addons_uninstall,
        bridge::commands::addons_get_health,
        bridge::commands::addons_set_api_key,
        bridge::commands::addons_delete_api_key,
        bridge::commands::addons_verify_api_key,
        bridge::commands::addons_update_state_by_uid,
        bridge::commands::addons_uninstall_by_uid,
        bridge::commands::addons_get_health_by_uid,
        bridge::commands::addons_set_api_key_by_uid,
        bridge::commands::addons_delete_api_key_by_uid,
        bridge::commands::addons_verify_api_key_by_uid,
        bridge::commands::addons_check_updates,
        bridge::commands::addons_check_update_by_uid,
        bridge::commands::addons_update_by_uid,
        bridge::commands::watchlist_add,
        bridge::commands::watchlist_remove,
        bridge::commands::watchlist_check,
        bridge::commands::favorites_add,
        bridge::commands::favorites_remove,
        bridge::commands::favorites_check,
        bridge::commands::watched_get_history,
        bridge::commands::watched_mark,
        bridge::commands::watched_remove,
        bridge::commands::library_get_status,
        bridge::commands::library_get_ids,
        bridge::commands::library_get_all_cards,
        bridge::commands::meta_status_get,
        bridge::commands::meta_status_get_batch,
        bridge::commands::watched_mutate,
        bridge::commands::watched_dismiss_up_next,
        bridge::commands::meta_get_ratings,
        bridge::commands::trailer_resolve,

        // ── Engine & Catalog Commands ────────────────────────────────────
        engine::commands::get_home_feed,
        engine::commands::get_trailer_keys,
        engine::commands::get_movies_feed,
        engine::commands::get_tv_feed,
        engine::commands::get_details_feed,
        engine::commands::get_person_feed,
        engine::commands::get_player_meta,
        engine::commands::get_media_card,
        engine::commands::get_tv_season_episodes,
        engine::commands::get_random_feed,
        engine::commands::search_catalog,
        engine::commands::clear_disk_cache,

        // ── Deep Link & Session Commands ─────────────────────────────────
        commands::parse_deep_link,
        commands::trigger_deep_link,
        commands::take_pending_auth_callback,
        commands::take_pending_addon_install,
        commands::get_core_session,
        commands::app_toggle_fullscreen,
        commands::app_is_fullscreen,
        bridge::commands::get_component_versions,

        // ── Player Commands ──────────────────────────────────────────────
        player::commands::player_init_window,
        player::commands::player_load,
        player::commands::player_play,
        player::commands::player_pause,
        player::commands::player_toggle_pause,
        player::commands::player_seek,
        player::commands::player_seek_relative,
        player::commands::player_set_volume,
        player::commands::player_set_zoom,
        player::commands::player_apply_config,
        player::commands::player_stop,
        player::commands::player_get_metadata,
        player::commands::player_get_audio_devices,
        player::commands::player_get_current_audio_device,
        player::commands::player_set_audio_device,
        player::commands::player_toggle_curved_display,
        player::commands::player_set_subtitle,
        player::commands::player_set_subtitle_delay,
        player::commands::player_set_subtitle_scale,
        player::commands::player_set_subtitle_position,
        player::commands::player_set_subtitle_styles,
        player::commands::player_set_audio_track,
        player::commands::player_set_video_track,
        player::commands::player_set_speed,
        player::commands::player_set_video_rotate,
        player::commands::player_set_aspect_ratio,
        player::commands::player_set_deinterlace,
        player::commands::player_toggle_audio_normalization,
        player::commands::player_screenshot,

        // ── Discord Presence Commands ────────────────────────────────────
        presence::presence_set_media,
        presence::presence_set_enabled,
        presence::presence_update_playback,
        presence::presence_clear,
        presence::presence_get_status,
    ]
}

/// Initialize the delulu_shell_lib as a standard Tauri v2 plugin
#[cfg(feature = "tauri")]
pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    use tauri::Manager;

    let session_store = RuntimeSessionStore::new();
    let bridge = CoreBridge::new(session_store.clone());

    tauri::plugin::Builder::<R>::new("delulu-shell")
        .setup({
            let session_store = session_store.clone();
            let bridge = bridge.clone();
            move |app, _api| {
                app.manage(session_store.clone());
                app.manage(bridge);

                let presence_manager = std::sync::Arc::new(presence::DiscordPresenceManager::new());
                app.manage(presence_manager.clone());

                let player_engine = player::create_tauri_player_engine(app);
                app.manage(player_engine);
                tauri::async_runtime::spawn(async move {
                    let mut interval = tokio::time::interval(std::time::Duration::from_millis(
                        presence::payload::PUSH_INTERVAL_MS,
                    ));
                    loop {
                        interval.tick().await;
                        presence_manager.tick_heartbeat();
                    }
                });

                // Initialize platform-provided sandbox cache directory
                if let Ok(cache_dir) = app.path().app_cache_dir() {
                    engine::disk_cache::init_cache_root(cache_dir);
                }

                // Background maintenance: prune expired or orphaned cache files
                tauri::async_runtime::spawn(async {
                    engine::disk_cache::prune_stale_cache().await;
                });

                // Initialize runtime on desktop (in-process, matching mobile)
                #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
                {
                    let store = session_store.clone();
                    tauri::async_runtime::spawn(async move {
                        let runner = runtime::desktop::DesktopInProcessRunner::new();
                        match runner.start().await {
                            Ok(session) => {
                                eprintln!(
                                    "[shell:desktop] In-process Core ready (http://127.0.0.1:{}, api_version: {})",
                                    session.port, session.api_version
                                );
                                store.set(session).await;
                            }
                            Err(e) => {
                                eprintln!("[shell:desktop] Core start error: {}", e);
                            }
                        }
                    });
                }

                // Initialize runtime on mobile (Android / iOS)
                #[cfg(any(target_os = "android", target_os = "ios"))]
                {
                    let store = session_store.clone();
                    tauri::async_runtime::spawn(async move {
                        let runner = runtime::mobile::MobileInProcessRunner::new(
                            runtime::mobile::MobileRuntimeConfig::default(),
                        );
                        match runner.start().await {
                            Ok(session) => {
                                eprintln!("[runtime::mobile] In-process Core started: {}", session.http_url);
                                store.set(session).await;
                            }
                            Err(e) => {
                                eprintln!("[runtime::mobile] Failed to start in-process Core: {}", e);
                            }
                        }
                    });
                }

                Ok(())
            }
        })
        .invoke_handler(invoke_handler())
        .build()
}
