use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Public Discord Application ID (Delulu). Safe to ship in client binaries.
pub const APPLICATION_ID: &str = "1578133509262807142";

/// Hosted squircle logo for the bottom-right corner badge and fallback poster.
pub const DELULU_LOGO_URL: &str = "https://delulu-addons.pages.dev/delulu-squircle.png";

pub const PROJECT_URL: &str = "https://github.com/delulu-org";
pub const TYPE_WATCHING: u8 = 3;
pub const MAX_FIELD: usize = 120;
pub const MAX_STATE: usize = 125;
pub const PUSH_INTERVAL_MS: u64 = 15_000;
pub const RETRY_INTERVAL_MS: u64 = 5_000;
pub const SEEK_TOLERANCE_MS: i64 = 3_000;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PresenceMedia {
    pub title: String,
    #[serde(default)]
    pub media_type: String,
    #[serde(default)]
    pub season_number: Option<u32>,
    #[serde(default)]
    pub episode_number: Option<u32>,
    #[serde(default)]
    pub episode_name: Option<String>,
    #[serde(default)]
    pub poster_url: Option<String>,
    #[serde(default)]
    pub release_year: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct PresenceSnapshot {
    pub media: PresenceMedia,
    pub is_playing: bool,
    pub is_buffering: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PresenceStatus {
    pub enabled: bool,
    pub connected: bool,
    pub has_media: bool,
    pub playing: bool,
    pub showing: bool,
}

impl PresenceSnapshot {
    pub fn is_playing_for_presence(&self) -> bool {
        self.is_playing || self.is_buffering
    }
}

pub fn clip(value: &str, limit: usize) -> String {
    let trimmed = value.trim();
    if trimmed.chars().count() <= limit {
        return trimmed.to_string();
    }
    let prefix: String = trimmed.chars().take(limit.saturating_sub(1)).collect();
    format!("{prefix}...")
}

/// Activity name prefixed by Discord with "Watching", e.g. `Delulu · Severance`.
pub fn activity_name(media: &PresenceMedia) -> String {
    let title = media.title.trim();
    if title.is_empty() {
        return "Delulu".to_string();
    }
    clip(&format!("Delulu · {title}"), MAX_FIELD)
}

pub fn large_image(poster_url: Option<&str>) -> String {
    match poster_url.map(str::trim) {
        Some(url) if url.starts_with("http://") || url.starts_with("https://") => url.to_string(),
        _ => DELULU_LOGO_URL.to_string(),
    }
}

/// Formats `S01E02 · Episode Name` for TV episodes, or release year / app tagline for movies.
pub fn state_line(media: &PresenceMedia) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let (Some(s), Some(e)) = (media.season_number, media.episode_number) {
        parts.push(format!("S{s:02}E{e:02}"));
    } else if let Some(s) = media.season_number {
        parts.push(format!("Season {s}"));
    }
    if let Some(ep) = media.episode_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        parts.push(ep.to_string());
    }
    if parts.is_empty() {
        if let Some(year) = media.release_year.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            return clip(year, MAX_STATE);
        }
        return "Watching on Delulu".to_string();
    }
    clip(&parts.join(" · "), MAX_STATE)
}

fn format_timestamp(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Dedupe key for everything visible on the card except the live position tick.
pub fn signature(snap: &PresenceSnapshot) -> String {
    let m = &snap.media;
    let playing = snap.is_playing_for_presence();
    let dur_s = snap.duration_secs.max(0.0) as u64;
    let paused_pos_s = if playing {
        0
    } else {
        snap.position_secs.max(0.0) as u64
    };
    format!(
        "{}|{}|{}|{}|{}|{}|playing={playing}|dur={dur_s}|ppos={paused_pos_s}",
        m.title.trim(),
        m.media_type.trim(),
        m.season_number.map(|v| v.to_string()).unwrap_or_default(),
        m.episode_number.map(|v| v.to_string()).unwrap_or_default(),
        m.episode_name.as_deref().unwrap_or("").trim(),
        m.poster_url.as_deref().unwrap_or("").trim(),
    )
}

pub fn build_activity(snap: &PresenceSnapshot, now_ms: u64) -> Value {
    let title = clip(&snap.media.title, MAX_FIELD);
    let playing = snap.is_playing_for_presence();
    let duration_ms = (snap.duration_secs.max(0.0) * 1000.0) as u64;

    let timestamps = if playing && duration_ms > 0 {
        let pos_ms = ((snap.position_secs.max(0.0) * 1000.0) as u64).min(duration_ms);
        let end_ms = now_ms.saturating_add(duration_ms.saturating_sub(pos_ms));
        let start_ms = end_ms.saturating_sub(duration_ms);
        Some(json!({
            "start": start_ms / 1000,
            "end": end_ms / 1000,
        }))
    } else {
        None
    };

    let base_state = state_line(&snap.media);
    let display_state = if playing {
        base_state
    } else if duration_ms > 0 {
        let pos_str = format_timestamp(snap.position_secs.min(snap.duration_secs.max(0.0)));
        let dur_str = format_timestamp(snap.duration_secs);
        clip(&format!("Paused · {pos_str} / {dur_str}"), MAX_STATE)
    } else {
        clip(&format!("Paused · {base_state}"), MAX_STATE)
    };

    let mut activity = json!({
        "type": TYPE_WATCHING,
        "name": activity_name(&snap.media),
        "details": title,
        "state": display_state,
        "assets": {
            "large_image": large_image(snap.media.poster_url.as_deref()),
            "large_text": title,
            "small_image": DELULU_LOGO_URL,
            "small_text": if playing { "Delulu" } else { "Delulu · Paused" },
        },
        "instance": true,
    });

    if let Some(ts) = timestamps {
        activity["timestamps"] = ts;
    }

    activity
}

pub fn set_activity_frame(activity: Value, pid: u32, nonce: &str) -> String {
    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": pid,
            "activity": activity,
        },
        "nonce": nonce,
    })
    .to_string()
}

pub fn clear_activity_frame(pid: u32, nonce: &str) -> String {
    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": pid,
            "activity": Value::Null,
        },
        "nonce": nonce,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_tv_watching_activity_with_poster_and_logo() {
        let snap = PresenceSnapshot {
            media: PresenceMedia {
                title: "Severance".into(),
                media_type: "tv".into(),
                season_number: Some(2),
                episode_number: Some(1),
                episode_name: Some("Hello, Ms. Cobel".into()),
                poster_url: Some("https://image.tmdb.org/t/p/w500/abc.jpg".into()),
                release_year: Some("2022".into()),
            },
            is_playing: true,
            is_buffering: false,
            position_secs: 60.0,
            duration_secs: 3000.0,
        };

        let act = build_activity(&snap, 1_700_000_000_000);
        assert_eq!(act["type"], 3);
        assert_eq!(act["name"], "Delulu · Severance");
        assert_eq!(act["details"], "Severance");
        assert_eq!(act["state"], "S02E01 · Hello, Ms. Cobel");
        assert_eq!(act["assets"]["large_image"], "https://image.tmdb.org/t/p/w500/abc.jpg");
        assert_eq!(act["assets"]["small_image"], DELULU_LOGO_URL);
        assert!(act["timestamps"]["start"].as_u64().is_some());
        assert!(act["timestamps"]["end"].as_u64().is_some());
    }

    #[test]
    fn signature_changes_when_poster_arrives() {
        let mut snap = PresenceSnapshot {
            media: PresenceMedia {
                title: "Dune".into(),
                ..Default::default()
            },
            is_playing: true,
            duration_secs: 7200.0,
            ..Default::default()
        };
        let sig1 = signature(&snap);
        snap.media.poster_url = Some("https://image.tmdb.org/t/p/w500/dune.jpg".into());
        let sig2 = signature(&snap);
        assert_ne!(sig1, sig2);
    }

    #[test]
    fn paused_activity_shows_frozen_position_and_runtime_in_state() {
        let snap = PresenceSnapshot {
            media: PresenceMedia {
                title: "Harry Potter".into(),
                release_year: Some("2001".into()),
                ..Default::default()
            },
            is_playing: false,
            is_buffering: false,
            position_secs: 4496.0, // 01:14:56
            duration_secs: 9531.0, // 02:38:51
        };
        let act = build_activity(&snap, 1_700_000_000_000);
        assert_eq!(act["state"], "Paused · 01:14:56 / 02:38:51");
        assert!(act.get("timestamps").is_none());
    }
}
