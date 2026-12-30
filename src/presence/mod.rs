pub mod manager;
pub mod payload;
pub mod transport;

#[cfg(feature = "tauri")]
use std::sync::Arc;
#[cfg(feature = "tauri")]
use tauri::State;

pub use manager::DiscordPresenceManager;
pub use payload::{PresenceMedia, PresenceStatus};
pub use transport::{register_mobile_transport, DiscordTransport};

#[cfg(feature = "tauri")]
#[tauri::command]
pub async fn presence_set_media(
    presence: State<'_, Arc<DiscordPresenceManager>>,
    media: PresenceMedia,
) -> Result<(), String> {
    presence.set_media(media);
    Ok(())
}

#[cfg(feature = "tauri")]
#[tauri::command]
pub async fn presence_set_enabled(
    presence: State<'_, Arc<DiscordPresenceManager>>,
    enabled: bool,
) -> Result<(), String> {
    presence.set_enabled(enabled);
    Ok(())
}

#[cfg(feature = "tauri")]
#[tauri::command]
pub async fn presence_update_playback(
    presence: State<'_, Arc<DiscordPresenceManager>>,
    is_playing: bool,
    is_buffering: bool,
    position_secs: Option<f64>,
    duration_secs: Option<f64>,
) -> Result<(), String> {
    if let (Some(pos), Some(dur)) = (position_secs, duration_secs) {
        presence.on_playback_time(pos, dur);
    }
    presence.on_playback_state(is_playing, is_buffering);
    Ok(())
}

#[cfg(feature = "tauri")]
#[tauri::command]
pub async fn presence_clear(
    presence: State<'_, Arc<DiscordPresenceManager>>,
) -> Result<(), String> {
    presence.clear();
    Ok(())
}

#[cfg(feature = "tauri")]
#[tauri::command]
pub async fn presence_get_status(
    presence: State<'_, Arc<DiscordPresenceManager>>,
) -> Result<PresenceStatus, String> {
    Ok(presence.status())
}
