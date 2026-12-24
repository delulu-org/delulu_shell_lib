use crate::engine::disk_cache;
use crate::engine::models::{DetailsPayload, EpisodeItem, PersonPayload, PlayerMetaPayload};
use crate::engine::tmdb;

pub async fn get_details_feed(media_type: &str, id: u64) -> Result<DetailsPayload, String> {
    let key = format!("{}_{}", media_type, id);

    // 1. Check L1 RAM / L2 Disk cache (~0-2ms)
    if let Some(entry) = disk_cache::read_cache_disk("details", &key).await {
        if let Ok(cached_payload) = serde_json::from_str::<DetailsPayload>(&entry.body) {
            if entry.is_fresh() && cached_payload.original_language.is_some() {
                return Ok(cached_payload);
            }

            // Stale-While-Revalidate: return instant cached data if it has original_language, re-fetch in background
            if cached_payload.original_language.is_some() {
                let mt = media_type.to_string();
                tokio::spawn(async move {
                    let _ = fetch_and_cache_details(&mt, id).await;
                });

                return Ok(cached_payload);
            }
        }
    }

    // 2. Cold miss: fetch fresh, persist to disk cache, and return
    fetch_and_cache_details(media_type, id).await
}

async fn fetch_and_cache_details(media_type: &str, id: u64) -> Result<DetailsPayload, String> {
    let payload = match media_type {
        "tv" => tmdb::fetch_tv_details(id).await?,
        _ => tmdb::fetch_movie_details(id).await?,
    };

    if let Ok(serialized) = serde_json::to_string(&payload) {
        let key = format!("{}_{}", media_type, id);
        disk_cache::write_cache_disk("details", &key, None, &serialized).await;
    }

    Ok(payload)
}

pub async fn get_tv_season_episodes(tv_id: u64, season_number: u32) -> Result<Vec<EpisodeItem>, String> {
    if season_number == 0 {
        return Err("Specials (season 0) are not allowed".to_string());
    }
    let key = format!("{}_s{}", tv_id, season_number);

    // 1. Check L1 RAM / L2 Disk cache
    if let Some(entry) = disk_cache::read_cache_disk("episodes", &key).await {
        if let Ok(episodes) = serde_json::from_str::<Vec<EpisodeItem>>(&entry.body) {
            if entry.is_fresh() {
                return Ok(episodes);
            }

            // SWR background refresh
            tokio::spawn(async move {
                let _ = fetch_and_cache_episodes(tv_id, season_number).await;
            });

            return Ok(episodes);
        }
    }

    fetch_and_cache_episodes(tv_id, season_number).await
}

async fn fetch_and_cache_episodes(tv_id: u64, season_number: u32) -> Result<Vec<EpisodeItem>, String> {
    let episodes = tmdb::fetch_season_episodes(tv_id, season_number).await?;
    if let Ok(serialized) = serde_json::to_string(&episodes) {
        let key = format!("{}_s{}", tv_id, season_number);
        disk_cache::write_cache_disk("episodes", &key, None, &serialized).await;
    }
    Ok(episodes)
}

pub async fn get_person_feed(id: u64) -> Result<PersonPayload, String> {
    let key = id.to_string();

    if let Some(entry) = disk_cache::read_cache_disk("person", &key).await {
        if let Ok(cached_payload) = serde_json::from_str::<PersonPayload>(&entry.body) {
            if entry.is_fresh() {
                return Ok(cached_payload);
            }
            tokio::spawn(async move {
                let _ = fetch_and_cache_person(id).await;
            });
            return Ok(cached_payload);
        }
    }

    fetch_and_cache_person(id).await
}

async fn fetch_and_cache_person(id: u64) -> Result<PersonPayload, String> {
    let payload = tmdb::fetch_person_details(id).await?;
    if let Ok(serialized) = serde_json::to_string(&payload) {
        disk_cache::write_cache_disk("person", &id.to_string(), None, &serialized).await;
    }
    Ok(payload)
}

pub async fn get_player_meta(
    media_type: &str,
    id: u64,
    season_number: Option<u32>,
    episode_number: Option<u32>,
) -> Result<PlayerMetaPayload, String> {
    let episodes_fut = async {
        if media_type == "tv" {
            if let Some(s) = season_number {
                if let Ok(episodes) = get_tv_season_episodes(id, s).await {
                    return Some(episodes);
                }
            }
        }
        None
    };

    let (details_res, episodes) = tokio::join!(
        get_details_feed(media_type, id),
        episodes_fut
    );
    let details = details_res?;
    let episode_name = episodes.as_ref().and_then(|eps| {
        episode_number.and_then(|e| eps.iter().find(|ep| ep.episode_number == e).map(|ep| ep.name.clone()))
    });

    Ok(PlayerMetaPayload {
        id: details.id,
        media_type: details.media_type,
        title: details.title,
        original_language: details.original_language,
        episode_name,
        logo_url: details.logo_url,
        backdrop_url: details.backdrop_path,
        poster_path: details.poster_path,
        release_year: details.release_year,
        seasons: details.seasons,
        episodes,
    })
}
