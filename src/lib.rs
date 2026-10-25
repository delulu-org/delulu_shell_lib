pub mod commands;
pub mod deeplink;
pub mod engine;
pub mod runtime;

use tauri::Manager;

pub use commands::*;
pub use runtime::{CoreSession, RuntimeSessionStore};

/// Initialize the delulu_shell_lib as a standard Tauri v2 plugin
pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    let session_store = RuntimeSessionStore::new();

    tauri::plugin::Builder::<R>::new("delulu_shell")
        .setup({
            let session_store = session_store.clone();
            move |app, _api| {
                app.manage(session_store.clone());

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
            commands::parse_deep_link,
            commands::trigger_deep_link,
            commands::get_core_session,
        ])
        .build()
}
