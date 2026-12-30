// ============================================================================
// Delulu Shell Lib - Player Trait & Unified Contracts
// Platform-agnostic player interface supporting MPV (desktop) & ExoPlayer (mobile)
// ============================================================================

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDevice {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerConfig {
    #[serde(default = "default_true")]
    pub hardware_decoding: bool,
    #[serde(default)]
    pub nvidia_gpu_processing: bool,
    #[serde(default)]
    pub surround_sound: bool,
    #[serde(default = "default_buffer")]
    pub playback_buffer: String,
    #[serde(default = "default_seek")]
    pub seek_time_seconds: u32,
    #[serde(default)]
    pub sub_size: Option<String>,
    #[serde(default)]
    pub sub_color: Option<String>,
    #[serde(default)]
    pub sub_outline_color: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_buffer() -> String {
    "256MiB".to_string()
}

fn default_seek() -> u32 {
    10
}

impl Default for PlayerConfig {
    fn default() -> Self {
        Self {
            hardware_decoding: true,
            nvidia_gpu_processing: false,
            surround_sound: false,
            playback_buffer: "256MiB".to_string(),
            seek_time_seconds: 10,
            sub_size: None,
            sub_color: None,
            sub_outline_color: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlaybackTimePayload {
    pub position: f64,
    pub duration: f64,
    #[serde(default)]
    pub buffered: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackStatePayload {
    pub is_playing: bool,
    pub is_buffering: bool,
    pub volume: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoReadyPayload {
    pub ready: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackEndedPayload {
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Chapter {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub time: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddedSubtitleTrack {
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub is_forced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AudioTrackItem {
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub channels: Option<u32>,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VideoTrackItem {
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub bitrate: Option<u64>,
    #[serde(default)]
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StreamMetadataPayload {
    #[serde(default)]
    pub chapters: Vec<Chapter>,
    #[serde(default)]
    pub embedded_subtitles: Vec<EmbeddedSubtitleTrack>,
    #[serde(default)]
    pub audio_tracks: Vec<AudioTrackItem>,
    #[serde(default)]
    pub video_tracks: Vec<VideoTrackItem>,
    #[serde(default)]
    pub video_w: u64,
    #[serde(default)]
    pub video_h: u64,
    #[serde(default)]
    pub video_codec: String,
    #[serde(default)]
    pub audio_codec: String,
    #[serde(default)]
    pub audio_channels: String,
    #[serde(default)]
    pub pixel_format: String,
    #[serde(default)]
    pub color_gamma: String,
    #[serde(default)]
    pub color_primaries: String,
    #[serde(default)]
    pub color_matrix: String,
    #[serde(default)]
    pub fps: f64,
    #[serde(default)]
    pub audio_normalized: bool,
}

/// Generic multiplatform contract that every underlying playback engine must fulfill
pub trait PlayerEngine: Send + Sync {
    /// Attach native window handle (HWND on Windows, Surface on Android, CALayer on iOS)
    fn init_window(&self, window_handle: isize) -> Result<(), String>;

    /// Load and prepare media with optional start position for resume playback
    fn load(&self, url: &str, title: &str, start_time: Option<f64>) -> Result<(), String>;

    /// Resume playback
    fn play(&self) -> Result<(), String>;

    /// Pause playback
    fn pause(&self) -> Result<(), String>;

    /// Toggle play/pause state
    fn toggle_pause(&self) -> Result<(), String>;

    /// Seek to absolute position in seconds with optional keyframes/exact flag
    fn seek(&self, seconds: f64, exact: Option<bool>) -> Result<(), String>;

    /// Seek relative to current position in seconds
    fn seek_relative(&self, delta_secs: f64) -> Result<(), String> {
        let _ = delta_secs;
        Ok(())
    }

    /// Set volume (0.0 - 100.0)
    fn set_volume(&self, volume: f64) -> Result<(), String>;

    /// Set video zoom (mpv video-zoom; 0.0 = fit, positive zooms in)
    fn set_zoom(&self, zoom: f64) -> Result<(), String> {
        let _ = zoom;
        Ok(())
    }

    /// Apply live client configuration (hardware acceleration, buffers, surround sound, RTX)
    fn apply_config(&self, config: &PlayerConfig) -> Result<(), String>;

    /// Stop playback and release surface
    fn stop(&self) -> Result<(), String>;

    /// Fetch decoded video & audio stream metadata (resolution, codecs, HDR, channels)
    fn get_metadata(&self) -> Result<StreamMetadataPayload, String> {
        Ok(StreamMetadataPayload::default())
    }

    /// Enumerate connected audio output devices
    fn get_audio_devices(&self) -> Result<Vec<AudioDevice>, String> {
        Ok(vec![])
    }

    /// Get current active audio device name
    fn get_current_audio_device(&self) -> Result<String, String> {
        Ok("auto".to_string())
    }

    /// Set audio output device on the fly
    fn set_audio_device(&self, _name: &str) -> Result<(), String> {
        Ok(())
    }

    /// Toggle virtual curved display shader hook
    fn toggle_curved_display(&self, _enabled: bool) -> Result<(), String> {
        Ok(())
    }

    /// Load or disable external subtitles
    fn set_subtitle(&self, _url: Option<&str>) -> Result<(), String> {
        Ok(())
    }

    /// Adjust subtitle delay in seconds (negative = earlier, positive = later)
    fn set_subtitle_delay(&self, _delay: f64) -> Result<(), String> {
        Ok(())
    }

    /// Adjust subtitle scale factor (1.0 = 100%)
    fn set_subtitle_scale(&self, _scale: f64) -> Result<(), String> {
        Ok(())
    }

    /// Adjust subtitle vertical position in pixels / offset
    fn set_subtitle_position(&self, _pos: i64) -> Result<(), String> {
        Ok(())
    }

    /// Apply subtitle appearance styling (color, background, outline, scale)
    fn set_subtitle_styles(
        &self,
        _color: Option<&str>,
        _bg_color: Option<&str>,
        _outline_color: Option<&str>,
        _scale: Option<f64>,
    ) -> Result<(), String> {
        Ok(())
    }

    /// Select active audio track by track ID (from container track-list id)
    fn set_audio_track(&self, _id: i64) -> Result<(), String> {
        Ok(())
    }

    /// Select active video track by track ID (e.g., HLS quality variant); <= 0 restores "auto"
    fn set_video_track(&self, _id: i64) -> Result<(), String> {
        Ok(())
    }

    /// Set playback speed multiplier (0.01 - 100.0)
    fn set_speed(&self, _speed: f64) -> Result<(), String> {
        Ok(())
    }

    /// Set video rotation angle in degrees (0, 90, 180, 270)
    fn set_video_rotate(&self, _degrees: i64) -> Result<(), String> {
        Ok(())
    }

    /// Set video aspect ratio override ("-1" for auto, "16:9", "4:3", "21:9", "2.35:1")
    fn set_aspect_ratio(&self, _ratio: &str) -> Result<(), String> {
        Ok(())
    }

    /// Enable or disable deinterlacing filter
    fn set_deinterlace(&self, _enabled: bool) -> Result<(), String> {
        Ok(())
    }

    /// Toggle dynamic audio loudness normalization filter (returns active state)
    fn toggle_audio_normalization(&self) -> Result<bool, String> {
        Ok(false)
    }

    /// Capture a screenshot (to optional filepath, optionally including subtitles)
    fn screenshot(&self, _filepath: Option<&str>, _include_subtitles: bool) -> Result<(), String> {
        Ok(())
    }
}
