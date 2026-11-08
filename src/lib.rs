pub mod bridge;
pub mod commands;
pub mod deeplink;
pub mod engine;
pub mod runtime;

use tauri::Manager;

pub use bridge::CoreBridge;
pub use commands::*;
pub use runtime::{CoreSession, RuntimeSessionStore};

/// Primary invoke handler (single canonical surface: clean REST-aligned command names)
pub fn invoke_handler<R: tauri::Runtime>() -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        // ── Clean REST-aligned Core Commands ─────────────────────────────
        bridge::commands::account_get,
        bridge::commands::account_create_local,
        bridge::commands::account_delete,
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
        bridge::commands::profiles_heartbeat,
        bridge::commands::profiles_release,
        bridge::commands::preferences_get,
        bridge::commands::preferences_update,
        bridge::commands::streams_resolve,
        bridge::commands::continue_watching_get,
        bridge::commands::continue_watching_save,
        bridge::commands::continue_watching_delete,
        bridge::commands::addons_list,
        bridge::commands::addons_install,
        bridge::commands::addons_custom_install,
        bridge::commands::watchlist_get,
        bridge::commands::watchlist_add,
        bridge::commands::watchlist_remove,
        bridge::commands::watchlist_check,
        bridge::commands::favorites_get,
        bridge::commands::favorites_add,
        bridge::commands::favorites_remove,
        bridge::commands::favorites_check,
        bridge::commands::watched_get_history,
        bridge::commands::watched_mark,
        bridge::commands::watched_remove,
        bridge::commands::library_get_status,
        bridge::commands::library_get_ids,
        bridge::commands::library_get_all_cards,
        bridge::commands::library_get_watchlist_cards,
        bridge::commands::library_get_favorites_cards,
        bridge::commands::meta_status_get,
        bridge::commands::meta_status_get_batch,
        bridge::commands::watched_mutate,

        // ── Engine & Catalog Commands ────────────────────────────────────
        engine::commands::get_home_feed,
        engine::commands::get_movies_feed,
        engine::commands::get_tv_feed,
        engine::commands::get_details_feed,
        engine::commands::get_media_card,
        engine::commands::get_tv_season_episodes,
        engine::commands::get_random_feed,
        engine::commands::get_hero_meta,
        engine::commands::get_trailer_video,
        engine::commands::search_catalog,
        engine::commands::clear_disk_cache,

        // ── Deep Link & Session Commands ─────────────────────────────────
        commands::parse_deep_link,
        commands::trigger_deep_link,
        commands::take_pending_auth_callback,
        commands::get_core_session,
    ]
}

/// Initialize the delulu_shell_lib as a standard Tauri v2 plugin
pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    let session_store = RuntimeSessionStore::new();
    let bridge = CoreBridge::new(session_store.clone());

    tauri::plugin::Builder::<R>::new("delulu-shell")
        .setup({
            let session_store = session_store.clone();
            let bridge = bridge.clone();
            move |app, _api| {
                app.manage(session_store.clone());
                app.manage(bridge);

                // Initialize platform-provided sandbox cache directory
                if let Ok(cache_dir) = app.path().app_cache_dir() {
                    engine::disk_cache::init_cache_root(cache_dir);
                }

                // Background maintenance: prune expired or orphaned cache files
                tauri::async_runtime::spawn(async {
                    engine::disk_cache::prune_stale_cache().await;
                });

                if let Err(e) = deeplink::setup_deep_link(app) {
                    eprintln!("[delulu_shell_lib::deeplink] Registration error: {}", e);
                }

                // Initialize runtime on desktop
                #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
                {
                    let supervisor = std::sync::Arc::new(runtime::desktop::DesktopProcessSupervisor::new());
                    // Keep supervisor alive in app state for the entire application lifecycle
                    app.manage(supervisor.clone());

                    let store = session_store.clone();
                    let sup = supervisor.clone();
                    tauri::async_runtime::spawn(async move {
                        match sup.start().await {
                            Ok(session) => {
                                eprintln!("[shell:desktop] Core session stored in memory (http://127.0.0.1:{}, api_version: {})", session.port, session.api_version);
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
