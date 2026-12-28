use super::models::{BrowseFeed, DetailsPayload, EpisodeItem, HomeFeed, MediaCard, PersonPayload, PlayerMetaPayload, SearchResult};
use super::{disk_cache, layouts, search, tmdb};

#[derive(serde::Deserialize)]
pub struct TrailerKeyQuery {
    pub media_type: String,
    pub tmdb_id: u64,
}

#[derive(serde::Serialize)]
pub struct TrailerKeyResult {
    pub media_type: String,
    pub tmdb_id: u64,
    pub video_id: Option<String>,
}

#[tauri::command]
pub async fn get_trailer_keys(items: Vec<TrailerKeyQuery>) -> Result<Vec<TrailerKeyResult>, String> {
    let futs = items.into_iter().take(5).map(|item| async move {
        let video_id = tmdb::fetch_trailer_key(&item.media_type, item.tmdb_id).await;
        TrailerKeyResult {
            media_type: item.media_type,
            tmdb_id: item.tmdb_id,
            video_id,
        }
    });
    Ok(futures_util::future::join_all(futs).await)
}

#[tauri::command]
pub async fn get_home_feed() -> Result<HomeFeed, String> {
    layouts::home::get_home_feed().await
}

#[tauri::command]
pub async fn get_movies_feed(page: u32, mood: Option<String>) -> Result<BrowseFeed, String> {
    layouts::movies::get_movies_feed(page, mood).await
}

#[tauri::command]
pub async fn get_tv_feed(page: u32, mood: Option<String>) -> Result<BrowseFeed, String> {
    layouts::tv::get_tv_feed(page, mood).await
}

#[tauri::command]
pub async fn get_details_feed(media_type: String, id: u64) -> Result<DetailsPayload, String> {
    layouts::details::get_details_feed(&media_type, id).await
}

#[tauri::command]
pub async fn get_person_feed(id: u64) -> Result<PersonPayload, String> {
    layouts::details::get_person_feed(id).await
}

#[tauri::command]
pub async fn get_player_meta(
    presence: tauri::State<'_, std::sync::Arc<crate::presence::DiscordPresenceManager>>,
    media_type: String,
    id: u64,
    season_number: Option<u32>,
    episode_number: Option<u32>,
) -> Result<PlayerMetaPayload, String> {
    let meta = layouts::details::get_player_meta(&media_type, id, season_number, episode_number).await?;
    presence.set_media(crate::presence::PresenceMedia {
        title: meta.title.clone(),
        media_type: meta.media_type.clone(),
        season_number,
        episode_number,
        episode_name: meta.episode_name.clone(),
        poster_url: meta.poster_path.clone(),
        release_year: meta.release_year.clone(),
    });
    Ok(meta)
}

#[tauri::command]
pub async fn get_media_card(media_type: String, id: u64) -> Result<MediaCard, String> {
    let key = format!("{}_{}", media_type, id);

    // 1. Check L1/L2 cache for dedicated lightweight library card (~0ms)
    if let Some(entry) = disk_cache::read_cache_disk("library_card", &key).await {
        if let Ok(card) = serde_json::from_str::<MediaCard>(&entry.body) {
            return Ok(card);
        }
    }

    // 2. Check if full details was already cached from browsing
    if let Some(entry) = disk_cache::read_cache_disk("details", &key).await {
        if let Ok(details) = serde_json::from_str::<DetailsPayload>(&entry.body) {
            return Ok(MediaCard {
                id: details.id,
                title: details.title,
                poster_path: details.poster_path,
                backdrop_path: None,
                media_type: details.media_type,
                release_year: details.release_year,
                rating: details.rating,
                overview: None,
                genres: vec![],
                logo_url: None,
            });
        }
    }

    // 3. Cold miss: fetch strictly lightweight card from TMDB (NO credits, NO images, NO seasons)
    let card = tmdb::fetch_lightweight_card(&media_type, id).await?;
    if let Ok(serialized) = serde_json::to_string(&card) {
        disk_cache::write_cache_disk("library_card", &key, None, &serialized).await;
    }
    Ok(card)
}

#[tauri::command]
pub async fn get_tv_season_episodes(tv_id: u64, season_number: u32) -> Result<Vec<EpisodeItem>, String> {
    layouts::details::get_tv_season_episodes(tv_id, season_number).await
}

#[tauri::command]
pub async fn get_random_feed(refresh: Option<bool>) -> Result<Vec<MediaCard>, String> {
    layouts::random::get_random_feed(refresh.unwrap_or(false)).await
}

#[tauri::command]
pub async fn search_catalog(query: String, media_type: Option<String>) -> Result<SearchResult, String> {
    search::parse_and_search(&query, media_type.as_deref()).await
}

#[tauri::command]
pub async fn clear_disk_cache() -> Result<(), String> {
    disk_cache::clear_all_cache().await
}
