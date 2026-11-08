use super::models::{BrowseFeed, DetailsPayload, EpisodeItem, HeroMeta, HomeFeed, MediaCard, SearchResult};
use super::{core_bridge, disk_cache, layouts, search, tmdb};

#[derive(serde::Deserialize)]
struct TmdbVideoItem {
    key: Option<String>,
    site: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    official: Option<bool>,
}

#[derive(serde::Deserialize)]
struct TmdbVideosResponse {
    results: Option<Vec<TmdbVideoItem>>,
}

fn pick_trailer_key(data: TmdbVideosResponse) -> Option<String> {
    let results = data.results?;
    let yt: Vec<_> = results
        .into_iter()
        .filter(|v| v.site.as_deref() == Some("YouTube") && v.key.is_some())
        .collect();

    // 1. Official Trailer
    if let Some(v) = yt.iter().find(|v| v.kind.as_deref() == Some("Trailer") && v.official == Some(true)) {
        return v.key.clone();
    }
    // 2. Any Trailer
    if let Some(v) = yt.iter().find(|v| v.kind.as_deref() == Some("Trailer")) {
        return v.key.clone();
    }
    // 3. Any Teaser
    if let Some(v) = yt.iter().find(|v| v.kind.as_deref() == Some("Teaser")) {
        return v.key.clone();
    }
    // 4. Any YouTube video
    yt.into_iter().next().and_then(|v| v.key)
}

async fn fetch_youtube_trailer(id: u64, media_type: &str) -> Option<String> {
    if media_type == "tv" {
        let latest_season = match layouts::details::get_details_feed("tv", id).await {
            Ok(details) => details
                .seasons
                .as_ref()
                .and_then(|s| s.iter().map(|item| item.season_number).filter(|&n| n > 0).max())
                .unwrap_or(1),
            Err(_) => 1,
        };

        let season_path = format!("/tv/{}/season/{}/videos?language=en-US", id, latest_season);
        if let Ok(resp) = tmdb::request(&season_path).send().await {
            if let Ok(data) = resp.json::<TmdbVideosResponse>().await {
                if let Some(key) = pick_trailer_key(data) {
                    return Some(key);
                }
            }
        }

        let tv_path = format!("/tv/{}/videos?language=en-US", id);
        if let Ok(resp) = tmdb::request(&tv_path).send().await {
            if let Ok(data) = resp.json::<TmdbVideosResponse>().await {
                if let Some(key) = pick_trailer_key(data) {
                    return Some(key);
                }
            }
        }
    } else {
        let movie_path = format!("/movie/{}/videos?language=en-US", id);
        if let Ok(resp) = tmdb::request(&movie_path).send().await {
            if let Ok(data) = resp.json::<TmdbVideosResponse>().await {
                if let Some(key) = pick_trailer_key(data) {
                    return Some(key);
                }
            }
        }
    }
    None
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
pub async fn get_media_card(media_type: String, id: u64) -> Result<MediaCard, String> {
    let key = format!("{}_{}", media_type, id);

    // 1. Check L1 RAM / L2 Disk cache (~0ms)
    if let Some(entry) = disk_cache::read_cache_disk("details", &key).await {
        if let Ok(details) = serde_json::from_str::<DetailsPayload>(&entry.body) {
            return Ok(MediaCard {
                id: details.id,
                title: details.title,
                poster_path: details.poster_path,
                backdrop_path: details.backdrop_path,
                media_type: details.media_type,
                release_year: details.release_year,
                rating: details.rating,
                overview: details.overview,
                genres: details.genres,
                logo_url: details.logo_url,
                imdb_rating: details.imdb_rating,
            });
        }
    }

    // 2. Cold miss: fetch details (which caches to disk), then extract lightweight MediaCard
    let details = layouts::details::get_details_feed(&media_type, id).await?;
    Ok(MediaCard {
        id: details.id,
        title: details.title,
        poster_path: details.poster_path,
        backdrop_path: details.backdrop_path,
        media_type: details.media_type,
        release_year: details.release_year,
        rating: details.rating,
        overview: details.overview,
        genres: details.genres,
        logo_url: details.logo_url,
        imdb_rating: details.imdb_rating,
    })
}

#[tauri::command]
pub async fn get_tv_season_episodes(tv_id: u64, season_number: u32) -> Result<Vec<EpisodeItem>, String> {
    layouts::details::get_tv_season_episodes(tv_id, season_number).await
}

#[tauri::command]
pub async fn get_random_feed() -> Result<Vec<MediaCard>, String> {
    layouts::random::get_random_feed().await
}

#[tauri::command]
pub async fn get_hero_meta(tmdb_id: u64, media_type: String) -> Result<HeroMeta, String> {
    let mut meta = core_bridge::get_hero_meta(tmdb_id, &media_type).await?;
    if meta.trailer_url.is_none() {
        meta.trailer_url = fetch_youtube_trailer(tmdb_id, &media_type).await;
    }
    Ok(meta)
}

#[tauri::command]
pub async fn get_trailer_video(id: u64, media_type: String) -> Result<Option<String>, String> {
    Ok(fetch_youtube_trailer(id, &media_type).await)
}

#[tauri::command]
pub async fn search_catalog(query: String) -> Result<SearchResult, String> {
    search::parse_and_search(&query).await
}

#[tauri::command]
pub async fn clear_disk_cache() -> Result<(), String> {
    disk_cache::clear_all_cache().await
}
