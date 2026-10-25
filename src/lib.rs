pub mod bridge;
pub mod commands;
pub mod deeplink;
pub mod engine;
pub mod runtime;

use tauri::Manager;

pub use bridge::CoreBridge;
pub use commands::*;
pub use runtime::{CoreSession, RuntimeSessionStore};

/// Initialize the delulu_shell_lib as a standard Tauri v2 plugin
pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    let session_store = RuntimeSessionStore::new();
    let bridge = CoreBridge::new(session_store.clone());

    tauri::plugin::Builder::<R>::new("delulu_shell")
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
                    let store = session_store.clone();
                    tauri::async_runtime::spawn(async move {
                        let supervisor = runtime::desktop::DesktopProcessSupervisor::new();
                        match supervisor.start().await {
                            Ok(session) => {
                                eprintln!("[runtime] Core connected: http://127.0.0.1:{}", session.port);
                                store.set(session).await;
                            }
                            Err(e) => {
                                eprintln!("[runtime] Core start error: {}", e);
                            }
                        }
                    });
                }

                Ok(())
            }
        })
        .invoke_handler(tauri::generate_handler![
            // Deep Link & Session
            commands::parse_deep_link,
            commands::trigger_deep_link,
            commands::get_core_session,

            // Core Bridge IPC
            bridge::commands::core_get_device_identity,
            bridge::commands::core_update_device_label,
            bridge::commands::core_get_account,
            bridge::commands::core_create_local_account,
            bridge::commands::core_cloud_signup,
            bridge::commands::core_cloud_login,
            bridge::commands::core_cloud_oauth_url,
            bridge::commands::core_cloud_callback,
            bridge::commands::core_switch_account,
            bridge::commands::core_list_accounts,
            bridge::commands::core_delete_account,
            bridge::commands::core_logout_account,
            bridge::commands::core_list_profiles,
            bridge::commands::core_create_profile,
            bridge::commands::core_setup_local_onboarding,
            bridge::commands::core_select_profile,
            bridge::commands::core_update_profile,
            bridge::commands::core_delete_profile,
            bridge::commands::core_set_pin,
            bridge::commands::core_heartbeat_profile,
            bridge::commands::core_release_profile,
            bridge::commands::core_resolve_streams,
            bridge::commands::core_get_continue_watching,
            bridge::commands::core_save_continue_watching,
            bridge::commands::core_list_installed_addons,
            bridge::commands::core_install_addon,

            // Engine & Catalog IPC
            engine::commands::get_home_feed,
            engine::commands::get_movies_feed,
            engine::commands::get_tv_feed,
            engine::commands::get_details_feed,
            engine::commands::get_tv_season_episodes,
            engine::commands::get_random_feed,
            engine::commands::get_hero_meta,
            engine::commands::get_trailer_video,
            engine::commands::search_catalog,
            engine::commands::clear_disk_cache,
        ])
        .build()
}
