// ============================================================================
// Delulu Shell Lib - Player Module
// Multiplatform factory and command registrations
// ============================================================================

#[cfg(feature = "tauri")]
pub mod commands;
pub mod traits;

#[cfg(target_os = "windows")]
pub mod mpv;

pub use traits::{PlayerConfig, PlayerEngine};

use std::path::PathBuf;
use std::sync::Arc;

use crate::events::ShellEventSink;
use crate::presence::DiscordPresenceManager;

/// Pure-Rust factory to instantiate the active platform `PlayerEngine`.
pub fn create_player_engine(
    events: Arc<dyn ShellEventSink>,
    presence: Option<Arc<DiscordPresenceManager>>,
    hwnd_provider: Option<Arc<dyn Fn() -> Option<isize> + Send + Sync>>,
    screenshot_dir: Option<PathBuf>,
) -> Arc<dyn PlayerEngine> {
    #[cfg(target_os = "windows")]
    {
        Arc::new(mpv::MpvEngine::new(events, presence, hwnd_provider, screenshot_dir))
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (events, presence, hwnd_provider, screenshot_dir);
        struct NoopPlayerEngine;
        impl PlayerEngine for NoopPlayerEngine {
            fn init_window(&self, _hwnd: isize) -> Result<(), String> {
                Ok(())
            }
            fn load(&self, _url: &str, _title: &str, _start_time: Option<f64>) -> Result<(), String> {
                Ok(())
            }
            fn play(&self) -> Result<(), String> {
                Ok(())
            }
            fn pause(&self) -> Result<(), String> {
                Ok(())
            }
            fn toggle_pause(&self) -> Result<(), String> {
                Ok(())
            }
            fn seek(&self, _seconds: f64, _exact: Option<bool>) -> Result<(), String> {
                Ok(())
            }
            fn set_volume(&self, _volume: f64) -> Result<(), String> {
                Ok(())
            }
            fn apply_config(&self, _config: &PlayerConfig) -> Result<(), String> {
                Ok(())
            }
            fn stop(&self) -> Result<(), String> {
                Ok(())
            }
        }
        Arc::new(NoopPlayerEngine)
    }
}

/// Tauri host factory wrapping `AppHandle` into `TauriEventSink`, `DiscordPresenceManager`,
/// main window HWND fallback, and OS picture directory.
#[cfg(feature = "tauri")]
pub fn create_tauri_player_engine<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> Arc<dyn PlayerEngine> {
    use tauri::Manager;

    let events: Arc<dyn ShellEventSink> = Arc::new(crate::TauriEventSink(app.clone()));
    let presence = app
        .try_state::<Arc<DiscordPresenceManager>>()
        .map(|s| Arc::clone(s.inner()));
    let app_for_hwnd = app.clone();
    let hwnd_provider: Option<Arc<dyn Fn() -> Option<isize> + Send + Sync>> =
        Some(Arc::new(move || {
            #[cfg(target_os = "windows")]
            {
                app_for_hwnd
                    .get_webview_window("main")
                    .and_then(|w| w.hwnd().ok())
                    .map(|h| h.0 as isize)
            }
            #[cfg(not(target_os = "windows"))]
            {
                None
            }
        }));
    let screenshot_dir = app.path().picture_dir().ok();

    create_player_engine(events, presence, hwnd_provider, screenshot_dir)
}
