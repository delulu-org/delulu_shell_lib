// ============================================================================
// Delulu Shell Lib - Player Tauri IPC Commands
// Platform-independent endpoints delegating directly to the PlayerEngine trait
// ============================================================================

use std::sync::Arc;
use tauri::State;
use super::traits::{AudioDevice, PlayerConfig, PlayerEngine, StreamMetadataPayload};

#[tauri::command]
pub async fn player_init_window(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    window_handle: isize,
) -> Result<(), String> {
    engine.init_window(window_handle)
}

#[tauri::command]
pub async fn player_load(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    url: String,
    title: String,
    start_time: Option<f64>,
) -> Result<(), String> {
    engine.load(&url, &title, start_time)
}

#[tauri::command]
pub async fn player_play(engine: State<'_, Arc<dyn PlayerEngine>>) -> Result<(), String> {
    engine.play()
}

#[tauri::command]
pub async fn player_pause(engine: State<'_, Arc<dyn PlayerEngine>>) -> Result<(), String> {
    engine.pause()
}

#[tauri::command]
pub async fn player_toggle_pause(engine: State<'_, Arc<dyn PlayerEngine>>) -> Result<(), String> {
    engine.toggle_pause()
}

#[tauri::command]
pub async fn player_seek(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    seconds: f64,
    exact: Option<bool>,
) -> Result<(), String> {
    engine.seek(seconds, exact)
}

#[tauri::command]
pub async fn player_seek_relative(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    delta: f64,
) -> Result<(), String> {
    engine.seek_relative(delta)
}

#[tauri::command]
pub async fn player_set_volume(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    volume: f64,
) -> Result<(), String> {
    engine.set_volume(volume)
}

#[tauri::command]
pub async fn player_set_zoom(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    zoom: f64,
) -> Result<(), String> {
    engine.set_zoom(zoom)
}

#[tauri::command]
pub async fn player_apply_config(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    config: PlayerConfig,
) -> Result<(), String> {
    engine.apply_config(&config)
}

#[tauri::command]
pub async fn player_stop(engine: State<'_, Arc<dyn PlayerEngine>>) -> Result<(), String> {
    engine.stop()
}

#[tauri::command]
pub async fn player_get_metadata(
    engine: State<'_, Arc<dyn PlayerEngine>>,
) -> Result<StreamMetadataPayload, String> {
    engine.get_metadata()
}

#[tauri::command]
pub async fn player_get_audio_devices(
    engine: State<'_, Arc<dyn PlayerEngine>>,
) -> Result<Vec<AudioDevice>, String> {
    engine.get_audio_devices()
}

#[tauri::command]
pub async fn player_get_current_audio_device(
    engine: State<'_, Arc<dyn PlayerEngine>>,
) -> Result<String, String> {
    engine.get_current_audio_device()
}

#[tauri::command]
pub async fn player_set_audio_device(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    name: String,
) -> Result<(), String> {
    engine.set_audio_device(&name)
}

#[tauri::command]
pub async fn player_toggle_curved_display(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    enabled: bool,
) -> Result<(), String> {
    engine.toggle_curved_display(enabled)
}

#[tauri::command]
pub async fn player_set_subtitle(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    url: Option<String>,
) -> Result<(), String> {
    engine.set_subtitle(url.as_deref())
}

#[tauri::command]
pub async fn player_set_subtitle_delay(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    delay: f64,
) -> Result<(), String> {
    engine.set_subtitle_delay(delay)
}

#[tauri::command]
pub async fn player_set_subtitle_scale(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    scale: f64,
) -> Result<(), String> {
    engine.set_subtitle_scale(scale)
}

#[tauri::command]
pub async fn player_set_subtitle_position(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    position: i64,
) -> Result<(), String> {
    engine.set_subtitle_position(position)
}

#[tauri::command]
pub async fn player_set_subtitle_styles(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    color: Option<String>,
    bg_color: Option<String>,
    outline_color: Option<String>,
    scale: Option<f64>,
) -> Result<(), String> {
    engine.set_subtitle_styles(
        color.as_deref(),
        bg_color.as_deref(),
        outline_color.as_deref(),
        scale,
    )
}

#[tauri::command]
pub async fn player_set_audio_track(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    id: i64,
) -> Result<(), String> {
    engine.set_audio_track(id)
}

#[tauri::command]
pub async fn player_set_video_track(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    id: i64,
) -> Result<(), String> {
    engine.set_video_track(id)
}

#[tauri::command]
pub async fn player_set_speed(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    speed: f64,
) -> Result<(), String> {
    engine.set_speed(speed)
}

#[tauri::command]
pub async fn player_set_video_rotate(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    degrees: i64,
) -> Result<(), String> {
    engine.set_video_rotate(degrees)
}

#[tauri::command]
pub async fn player_set_aspect_ratio(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    ratio: String,
) -> Result<(), String> {
    engine.set_aspect_ratio(&ratio)
}

#[tauri::command]
pub async fn player_set_deinterlace(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    enabled: bool,
) -> Result<(), String> {
    engine.set_deinterlace(enabled)
}

#[tauri::command]
pub async fn player_toggle_audio_normalization(
    engine: State<'_, Arc<dyn PlayerEngine>>,
) -> Result<bool, String> {
    engine.toggle_audio_normalization()
}

#[tauri::command]
pub async fn player_screenshot(
    engine: State<'_, Arc<dyn PlayerEngine>>,
    filepath: Option<String>,
    include_subtitles: Option<bool>,
) -> Result<(), String> {
    engine.screenshot(filepath.as_deref(), include_subtitles.unwrap_or(true))
}
