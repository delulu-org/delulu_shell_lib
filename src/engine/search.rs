use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::models::{MediaCard, SearchResult};
use super::tmdb;

const MIN_QUERY_CHARS: usize = 2;
const DEBOUNCE_MS: u64 = 220;
const SEARCH_CACHE_TTL: Duration = Duration::from_secs(300);
const SEARCH_CACHE_MAX_ENTRIES: usize = 64;
const USE_DIRECT_SEARCH: bool = true;

static SEARCH_GENERATION: AtomicU64 = AtomicU64::new(0);
static SEARCH_CACHE: LazyLock<Mutex<HashMap<String, (Instant, Vec<MediaCard>)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Debug, Deserialize)]
struct TmdbMultiSearchResponse {
    #[serde(default)]
    results: Vec<TmdbMultiSearchItem>,
}

#[derive(Debug, Deserialize)]
struct TmdbMultiSearchItem {
    id: u64,
    media_type: Option<String>,
    title: Option<String>,
    name: Option<String>,
    poster_path: Option<String>,
    profile_path: Option<String>,
    release_date: Option<String>,
    first_air_date: Option<String>,
    vote_average: Option<f64>,
}

pub async fn parse_and_search(query: &str, media_type: Option<&str>) -> Result<SearchResult, String> {
    let trimmed = query.trim();
    if trimmed.chars().count() < MIN_QUERY_CHARS {
        return Ok(SearchResult::Catalog { items: vec![] });
    }

    let filter = match media_type {
        Some("movie") => "movie",
        Some("tv") => "tv",
        Some("person") => "person",
        _ => "all",
    };

    let cache_key = format!("{filter}:{}", trimmed.to_lowercase());
    if let Ok(guard) = SEARCH_CACHE.lock() {
        if let Some((inserted_at, cached)) = guard.get(&cache_key) {
            if inserted_at.elapsed() < SEARCH_CACHE_TTL {
                return Ok(SearchResult::Catalog {
                    items: cached.clone(),
                });
            }
        }
    }

    // Shell-side debounce: only the latest in-flight search hits upstream
    let my_gen = SEARCH_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    tokio::time::sleep(Duration::from_millis(DEBOUNCE_MS)).await;
    if SEARCH_GENERATION.load(Ordering::SeqCst) != my_gen {
        return Ok(SearchResult::Catalog { items: vec![] });
    }

    let encoded: String = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect();
    let endpoint = match filter {
        "movie" => "movie",
        "tv" => "tv",
        "person" => "person",
        _ => "multi",
    };
    let path = format!("/search/{endpoint}?query={encoded}&include_adult=false");

    let direct_key = if USE_DIRECT_SEARCH {
        tmdb::search_key()
    } else {
        String::new()
    };
    let req = if !direct_key.is_empty() {
        tmdb::direct_search_request(&path, &direct_key)
    } else {
        tmdb::request(&path)
    };

    let resp = req
        .send()
        .await
        .map_err(|e| format!("search request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("search upstream returned {}", resp.status()));
    }

    let body: TmdbMultiSearchResponse = resp
        .json()
        .await
        .map_err(|e| format!("search parse failed: {e}"))?;

    if SEARCH_GENERATION.load(Ordering::SeqCst) != my_gen {
        return Ok(SearchResult::Catalog { items: vec![] });
    }

    let items: Vec<MediaCard> = body
        .results
        .into_iter()
        .filter_map(|item| {
            let resolved_type = if filter == "all" {
                match item.media_type.as_deref() {
                    Some("movie") => "movie",
                    Some("tv") => "tv",
                    Some("person") => "person",
                    _ => return None,
                }
            } else {
                filter
            };
            let title = item.title.or(item.name)?;
            if title.trim().is_empty() {
                return None;
            }
            let poster_path = if resolved_type == "person" {
                item.profile_path
                    .as_deref()
                    .map(|p| tmdb::profile_url(p, "w185"))
            } else {
                item.poster_path
                    .as_deref()
                    .map(|p| tmdb::poster_url(p, "w342"))
            };
            let date = item.release_date.or(item.first_air_date);
            let release_year = date
                .as_deref()
                .and_then(|d| d.get(..4))
                .map(str::to_string);

            Some(MediaCard {
                id: item.id,
                media_type: resolved_type.to_string(),
                title,
                poster_path,
                backdrop_path: None,
                release_year,
                rating: item.vote_average,
                overview: None,
                logo_url: None,
                genres: vec![],
            })
        })
        .collect();

    if let Ok(mut guard) = SEARCH_CACHE.lock() {
        let now = Instant::now();
        guard.retain(|_, (ts, _)| now.duration_since(*ts) < SEARCH_CACHE_TTL);
        if guard.len() >= SEARCH_CACHE_MAX_ENTRIES {
            if let Some(oldest_key) = guard
                .iter()
                .min_by_key(|(_, (ts, _))| *ts)
                .map(|(k, _)| k.clone())
            {
                guard.remove(&oldest_key);
            }
        }
        guard.insert(cache_key, (now, items.clone()));
    }

    Ok(SearchResult::Catalog { items })
}
