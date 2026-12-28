use crate::engine::models::VideoItem;
use hmac::{Hmac, Mac};
use serde::Deserialize;
use sha2::Sha256;
use std::env;
use std::time::{SystemTime, UNIX_EPOCH};

type HmacSha256 = Hmac<Sha256>;

const IMAGE_BASE: &str = "https://image.tmdb.org/t/p";

pub fn poster_url(path: &str, size: &str) -> String {
    format!("{}/{}{}", IMAGE_BASE, size, path)
}

pub fn backdrop_url(path: &str, size: &str) -> String {
    format!("{}/{}{}", IMAGE_BASE, size, path)
}

pub fn profile_url(path: &str, size: &str) -> String {
    if path.starts_with("http") {
        path.to_string()
    } else {
        format!("{}/{}{}", IMAGE_BASE, size, path)
    }
}

fn gateway_url() -> String {
    #[cfg(debug_assertions)]
    if let Ok(val) = env::var("DELULU_GATEWAY_URL") {
        if !val.is_empty() {
            return val.trim_end_matches('/').to_string();
        }
    }
    obfstr::obfstr!(env!("DELULU_GATEWAY_URL"))
        .trim_end_matches('/')
        .to_string()
}

fn compute_signature(pathname: &str, timestamp: i64) -> String {
    let payload = format!("{}:{}", pathname, timestamp);
    
    #[cfg(debug_assertions)]
    if let Ok(override_secret) = env::var("DELULU_HMAC_SECRET") {
        if !override_secret.is_empty() {
            let mut mac = match HmacSha256::new_from_slice(override_secret.as_bytes()) {
                Ok(m) => m,
                Err(_) => return String::new(),
            };
            mac.update(payload.as_bytes());
            return hex::encode(mac.finalize().into_bytes());
        }
    }

    let embedded_secret = obfstr::obfbytes!(env!("DELULU_HMAC_SECRET").as_bytes());
    let mut mac = match HmacSha256::new_from_slice(embedded_secret) {
        Ok(m) => m,
        Err(_) => return String::new(),
    };
    mac.update(payload.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

fn tmdb_url(path: &str) -> String {
    format!("{}/v1{}", gateway_url(), path)
}

pub(super) fn search_key() -> String {
    #[cfg(debug_assertions)]
    if let Ok(val) = env::var("DELULU_SEARCH_KEY") {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    obfstr::obfstr!(env!("DELULU_SEARCH_KEY"))
        .trim()
        .to_string()
}

pub(super) fn direct_search_request(path: &str, key: &str) -> reqwest::RequestBuilder {
    let base = format!("https://api.themoviedb.org/3{}", path);
    if key.starts_with("eyJ") {
        GLOBAL_HTTP_CLIENT.get(base).bearer_auth(key)
    } else {
        let sep = if base.contains('?') { '&' } else { '?' };
        let url = format!("{base}{sep}api_key={key}");
        GLOBAL_HTTP_CLIENT.get(url)
    }
}

/// Signed GET request against the gateway.
/// `path` must start with a leading `/` and NOT include the `/v1` prefix
/// (e.g. `/feed/home`, `/movie/550`). Used by the dynamic TMDB proxy paths
/// and by `feed_client` for the precomputed feeds.
pub fn request(path: &str) -> reqwest::RequestBuilder {
    Client::new().get(&tmdb_url(path))
}

use std::sync::LazyLock;

static GLOBAL_HTTP_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .pool_idle_timeout(std::time::Duration::from_secs(120))
        .pool_max_idle_per_host(20)
        .tcp_keepalive(std::time::Duration::from_secs(60))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
});

struct Client;

impl Client {
    fn new() -> Self {
        Self
    }

    fn get(&self, url: &str) -> reqwest::RequestBuilder {
        let pathname = if let Some(idx) = url.find("/v1") {
            let after = &url[idx..];
            after.split('?').next().unwrap_or(after)
        } else {
            "/v1"
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let sig = compute_signature(pathname, now);

        GLOBAL_HTTP_CLIENT
            .get(url)
            .header("X-Delulu-Timestamp", now.to_string())
            .header("X-Delulu-Signature", sig)
    }
}

use crate::engine::models::{
    CastMember, DetailsPayload, EpisodeItem, PersonCreditItem, PersonExternalIds, PersonPayload, SeasonItem,
};

// ── API fetch functions ───────────────────────────────────────────────────────

// NOTE: Prior to the migration, this module exposed the raw feed fetch helpers
// (`fetch_trending_all`, `fetch_trending_hero`, `fetch_popular_*`,
// `fetch_top_rated_*`, `fetch_discover_*`, `fetch_*_by_genre`, ...) that the
// layout modules used to compose Home / Browse / Random feeds locally via
// several orchestrated TMDB calls.
//
// Those feeds are now precomputed server-side on the gateway (delulu-cdn) and
// consumed in a single request by `crate::engine::feed_client`. Only the
// fetch helpers that back details pages, seasons, logos, and cast remain here.

#[derive(Debug, Deserialize)]
pub struct TmdbLogoItemRaw {
    pub aspect_ratio: Option<f64>,
    pub file_path: Option<String>,
    pub height: Option<u32>,
    pub width: Option<u32>,
    pub iso_639_1: Option<String>,
    pub vote_average: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct TmdbImagesRaw {
    pub logos: Option<Vec<TmdbLogoItemRaw>>,
}

pub fn pick_best_logo(logos: Option<&[TmdbLogoItemRaw]>) -> Option<String> {
    let list = logos?;
    if list.is_empty() {
        return None;
    }
    let has_file = |l: &&TmdbLogoItemRaw| l.file_path.is_some();
    let raster = |l: &&TmdbLogoItemRaw| {
        l.file_path
            .as_deref()
            .is_some_and(|p| !p.to_ascii_lowercase().ends_with(".svg"))
    };
    let en = |l: &&TmdbLogoItemRaw| l.iso_639_1.as_deref() == Some("en");
    // Prefer a rasterized (English) logo. TMDB's .svg variants are black
    // vectors that vanish on dark hero/detail backdrops, so use them last.
    let chosen = list
        .iter()
        .find(|l| en(l) && raster(l))
        .or_else(|| list.iter().find(|l| en(l) && has_file(l)))
        .or_else(|| list.iter().find(|l| raster(l)))
        .or_else(|| list.iter().find(|l| has_file(l)))?;
    chosen.file_path.as_deref().map(|p| format!("{}/w500{}", IMAGE_BASE, p))
}

pub async fn fetch_logo(id: u64, media_type: &str) -> Option<String> {
    let client = Client::new();
    let mt = if media_type == "tv" { "tv" } else { "movie" };
    let url = format!(
        "{}?include_image_language=en,null",
        tmdb_url(&format!("/{}/{}/images", mt, id)),
    );
    let resp = client.get(&url).send().await.ok()?;
    let raw: TmdbImagesRaw = resp.json().await.ok()?;
    pick_best_logo(raw.logos.as_deref())
}

#[derive(Debug, Deserialize)]
pub struct TmdbGenre {
    pub id: u64,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct TmdbCastRaw {
    pub id: u64,
    pub name: Option<String>,
    pub character: Option<String>,
    pub profile_path: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TmdbCreditsRaw {
    pub cast: Option<Vec<TmdbCastRaw>>,
}

#[derive(Debug, Deserialize)]
pub struct TmdbVideoRaw {
    pub key: Option<String>,
    pub name: Option<String>,
    pub site: Option<String>,
    #[serde(rename = "type")]
    pub video_type: Option<String>,
    pub official: Option<bool>,
    pub published_at: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TmdbVideosRaw {
    pub results: Option<Vec<TmdbVideoRaw>>,
}

#[derive(Debug, Deserialize)]
pub struct TmdbMovieDetailsRaw {
    pub id: u64,
    pub title: Option<String>,
    pub overview: Option<String>,
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
    pub release_date: Option<String>,
    pub vote_average: Option<f64>,
    pub runtime: Option<u32>,
    pub genres: Option<Vec<TmdbGenre>>,
    pub images: Option<TmdbImagesRaw>,
    pub tagline: Option<String>,
    pub credits: Option<TmdbCreditsRaw>,
    pub original_language: Option<String>,
    pub videos: Option<TmdbVideosRaw>,
}

#[derive(Debug, Deserialize)]
pub struct TmdbSeasonRaw {
    pub id: u64,
    pub season_number: u32,
    pub name: Option<String>,
    pub episode_count: Option<u32>,
    pub poster_path: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TmdbTvDetailsRaw {
    pub id: u64,
    pub name: Option<String>,
    pub overview: Option<String>,
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
    pub first_air_date: Option<String>,
    pub last_air_date: Option<String>,
    pub in_production: Option<bool>,
    pub status: Option<String>,
    pub vote_average: Option<f64>,
    pub episode_run_time: Option<Vec<u32>>,
    pub genres: Option<Vec<TmdbGenre>>,
    pub images: Option<TmdbImagesRaw>,
    pub tagline: Option<String>,
    pub seasons: Option<Vec<TmdbSeasonRaw>>,
    pub credits: Option<TmdbCreditsRaw>,
    pub original_language: Option<String>,
    pub videos: Option<TmdbVideosRaw>,
}

#[derive(Debug, Deserialize)]
pub struct TmdbEpisodeRaw {
    pub id: u64,
    pub episode_number: u32,
    pub season_number: u32,
    pub name: Option<String>,
    pub overview: Option<String>,
    pub still_path: Option<String>,
    pub runtime: Option<u32>,
    pub air_date: Option<String>,
    pub vote_average: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct TmdbSeasonDetailsRaw {
    pub id: u64,
    pub season_number: u32,
    pub name: Option<String>,
    pub episodes: Option<Vec<TmdbEpisodeRaw>>,
}

pub async fn fetch_season_episodes(tv_id: u64, season_number: u32) -> Result<Vec<EpisodeItem>, String> {
    if season_number == 0 {
        return Err("Specials (season 0) are not allowed".to_string());
    }
    let client = Client::new();
    let url = format!(
        "{}?language=en-US",
        tmdb_url(&format!("/tv/{}/season/{}", tv_id, season_number)),
    );
    let raw: TmdbSeasonDetailsRaw = client
        .get(&url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let episodes = raw.episodes.unwrap_or_default().into_iter().map(|ep| {
        EpisodeItem {
            id: ep.id,
            episode_number: ep.episode_number,
            season_number: ep.season_number,
            name: ep.name.unwrap_or_else(|| format!("Episode {}", ep.episode_number)),
            overview: ep.overview,
            still_path: ep.still_path.as_deref().map(|p| format!("{}/w300{}", IMAGE_BASE, p)),
            runtime: ep.runtime,
            air_date: ep.air_date,
            rating: ep.vote_average,
        }
    }).collect();

    Ok(episodes)
}

fn extract_youtube_videos(raw: Option<TmdbVideosRaw>) -> Vec<VideoItem> {
    let mut seen = std::collections::HashSet::new();
    let mut items: Vec<VideoItem> = raw
        .and_then(|v| v.results)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| {
            if !v.site.as_deref().is_some_and(|s| s.eq_ignore_ascii_case("YouTube")) {
                return None;
            }
            let video_type = v.video_type?;
            if video_type != "Trailer" && video_type != "Teaser" {
                return None;
            }
            let key = v.key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty())?;
            if !seen.insert(key.clone()) {
                return None;
            }
            let name = v.name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| video_type.clone());
            Some(VideoItem {
                key,
                name,
                video_type,
                official: v.official.unwrap_or(false),
                published_at: v.published_at,
            })
        })
        .collect();

    items.sort_by(|a, b| {
        let rank = |t: &str| if t == "Trailer" { 0u8 } else { 1u8 };
        rank(&a.video_type)
            .cmp(&rank(&b.video_type))
            .then_with(|| b.official.cmp(&a.official))
            .then_with(|| b.published_at.cmp(&a.published_at))
    });
    items
}

pub async fn fetch_trailer_key(media_type: &str, id: u64) -> Option<String> {
    let mt = if media_type == "tv" { "tv" } else { "movie" };
    let url = format!("{}?language=en-US", tmdb_url(&format!("/{}/{}/videos", mt, id)));
    let raw: TmdbVideosRaw = Client::new()
        .get(&url)
        .send()
        .await
        .ok()?
        .json()
        .await
        .ok()?;
    extract_youtube_videos(Some(raw)).into_iter().next().map(|v| v.key)
}

pub async fn fetch_movie_details(id: u64) -> Result<DetailsPayload, String> {
    let client = Client::new();
    let url = format!(
        "{}?language=en-US&append_to_response=images,credits,videos&include_image_language=en,null",
        tmdb_url(&format!("/movie/{}", id)),
    );
    let raw: TmdbMovieDetailsRaw = client
        .get(&url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let year = raw.release_date.as_deref()
        .and_then(|d| d.split('-').next())
        .map(str::to_string);
    let genres = raw.genres.unwrap_or_default().into_iter().map(|g| g.name).collect();
    let logo_url = pick_best_logo(raw.images.as_ref().and_then(|i| i.logos.as_deref()));

    let cast: Vec<CastMember> = raw.credits
        .and_then(|c| c.cast)
        .unwrap_or_default()
        .into_iter()
        .take(20)
        .filter_map(|c| {
            let name = c.name?;
            Some(CastMember {
                id: c.id,
                name,
                character: c.character,
                profile_path: c.profile_path.as_deref().map(|p| profile_url(p, "w185")),
            })
        })
        .collect();

    let videos = extract_youtube_videos(raw.videos);

    Ok(DetailsPayload::from_tmdb(
        raw.id,
        raw.title.unwrap_or_default(),
        "movie".to_string(),
        raw.overview,
        raw.backdrop_path.as_deref().map(|p| backdrop_url(p, "original")),
        raw.poster_path.as_deref().map(|p| poster_url(p, "w500")),
        year,
        raw.vote_average,
        genres,
        raw.runtime,
        logo_url,
        raw.tagline,
    ).with_cast(cast).with_original_language(raw.original_language).with_videos(videos))
}

pub async fn fetch_tv_details(id: u64) -> Result<DetailsPayload, String> {
    let client = Client::new();
    let url = format!(
        "{}?language=en-US&append_to_response=images,credits,videos&include_image_language=en,null",
        tmdb_url(&format!("/tv/{}", id)),
    );
    let raw: TmdbTvDetailsRaw = client
        .get(&url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let year = raw.first_air_date.as_deref()
        .and_then(|d| d.split('-').next())
        .map(str::to_string);
    let genres = raw.genres.unwrap_or_default().into_iter().map(|g| g.name).collect();
    let runtime = raw.episode_run_time.and_then(|r| r.into_iter().next());
    let logo_url = pick_best_logo(raw.images.as_ref().and_then(|i| i.logos.as_deref()));

    let cast: Vec<CastMember> = raw.credits
        .and_then(|c| c.cast)
        .unwrap_or_default()
        .into_iter()
        .take(20)
        .filter_map(|c| {
            let name = c.name?;
            Some(CastMember {
                id: c.id,
                name,
                character: c.character,
                profile_path: c.profile_path.as_deref().map(|p| profile_url(p, "w185")),
            })
        })
        .collect();

    let seasons = raw.seasons.map(|list| {
        list.into_iter()
            .filter(|s| s.season_number > 0)
            .map(|s| {
            SeasonItem {
                id: s.id,
                season_number: s.season_number,
                name: s.name.unwrap_or_else(|| format!("Season {}", s.season_number)),
                episode_count: s.episode_count.unwrap_or(0),
                poster_path: s.poster_path.as_deref().map(|p| poster_url(p, "w342")),
                episodes: vec![],
            }
        }).collect()
    });

    let end_year = raw
        .last_air_date
        .as_deref()
        .and_then(|d| d.split('-').next())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let is_ongoing = Some(
        raw.in_production.unwrap_or(false)
            || matches!(raw.status.as_deref(), Some("Returning Series") | Some("In Production")),
    );
    let videos = extract_youtube_videos(raw.videos);

    let mut payload = DetailsPayload::from_tmdb(
        raw.id,
        raw.name.unwrap_or_default(),
        "tv".to_string(),
        raw.overview,
        raw.backdrop_path.as_deref().map(|p| backdrop_url(p, "original")),
        raw.poster_path.as_deref().map(|p| poster_url(p, "w500")),
        year,
        raw.vote_average,
        genres,
        runtime,
        logo_url,
        raw.tagline,
    ).with_seasons(seasons).with_cast(cast).with_original_language(raw.original_language).with_videos(videos);
    payload.end_year = end_year;
    payload.is_ongoing = is_ongoing;
    Ok(payload)
}

#[derive(Debug, Deserialize)]
struct TmdbLightweightTitleRaw {
    pub id: u64,
    pub title: Option<String>,
    pub name: Option<String>,
    pub poster_path: Option<String>,
    pub release_date: Option<String>,
    pub first_air_date: Option<String>,
    pub vote_average: Option<f64>,
}

/// Lightweight fetch strictly for library grid cards.
/// Never fetches credits, images, seasons, or backdrops from TMDB.
pub async fn fetch_lightweight_card(media_type: &str, id: u64) -> Result<crate::engine::models::MediaCard, String> {
    let client = Client::new();
    let mt = if media_type == "tv" { "tv" } else { "movie" };
    let url = format!("{}?language=en-US", tmdb_url(&format!("/{}/{}", mt, id)));

    let raw: TmdbLightweightTitleRaw = client
        .get(&url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let year = raw.release_date.as_deref()
        .or(raw.first_air_date.as_deref())
        .and_then(|d| d.split('-').next())
        .map(str::to_string);

    Ok(crate::engine::models::MediaCard {
        id: raw.id,
        media_type: mt.to_string(),
        title: raw.title.or(raw.name).unwrap_or_default(),
        poster_path: raw.poster_path.as_deref().map(|p| poster_url(p, "w500")),
        release_year: year,
        rating: raw.vote_average,
        backdrop_path: None,
        overview: None,
        genres: vec![],
        logo_url: None,
    })
}

#[derive(Debug, Deserialize)]
struct TmdbPersonExternalIdsRaw {
    imdb_id: Option<String>,
    instagram_id: Option<String>,
    twitter_id: Option<String>,
    youtube_id: Option<String>,
    tiktok_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TmdbPersonCreditRaw {
    id: u64,
    media_type: Option<String>,
    title: Option<String>,
    name: Option<String>,
    poster_path: Option<String>,
    release_date: Option<String>,
    first_air_date: Option<String>,
    vote_average: Option<f64>,
    vote_count: Option<u64>,
    popularity: Option<f64>,
    genre_ids: Option<Vec<u64>>,
    character: Option<String>,
    order: Option<u32>,
    episode_count: Option<u32>,
    department: Option<String>,
    job: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TmdbPersonCombinedCreditsRaw {
    cast: Option<Vec<TmdbPersonCreditRaw>>,
    crew: Option<Vec<TmdbPersonCreditRaw>>,
}

#[derive(Debug, Deserialize)]
struct TmdbPersonDetailsRaw {
    id: u64,
    name: Option<String>,
    known_for_department: Option<String>,
    biography: Option<String>,
    birthday: Option<String>,
    deathday: Option<String>,
    place_of_birth: Option<String>,
    profile_path: Option<String>,
    also_known_as: Option<Vec<String>>,
    external_ids: Option<TmdbPersonExternalIdsRaw>,
    combined_credits: Option<TmdbPersonCombinedCreditsRaw>,
}

fn non_empty(val: Option<String>) -> Option<String> {
    val.and_then(|s| {
        let trimmed = s.trim();
        if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
    })
}

fn is_self_or_doc_noise(item: &TmdbPersonCreditRaw, known_for_dept: &str) -> bool {
    let genres = item.genre_ids.as_deref().unwrap_or(&[]);
    if genres.contains(&10767) || genres.contains(&10763) {
        return true;
    }
    if genres.contains(&99) && known_for_dept == "Acting" {
        return true;
    }
    let ch = item.character.as_deref().unwrap_or("").to_ascii_lowercase();
    ch == "self"
        || ch.starts_with("self ")
        || ch.starts_with("self-")
        || ch.contains("himself")
        || ch.contains("herself")
        || ch.contains("archive footage")
}

fn score_credit(item: &TmdbPersonCreditRaw, is_crew: bool, known_for_dept: &str, media_type: &str) -> f64 {
    if item.poster_path.is_none() || is_self_or_doc_noise(item, known_for_dept) {
        return 0.0;
    }
    let votes = item.vote_count.unwrap_or(0) as f64;
    let pop = item.popularity.unwrap_or(0.0);
    let rating = item.vote_average.unwrap_or(0.0);

    let mut dept_factor = if known_for_dept == "Acting" {
        if is_crew {
            0.15
        } else {
            let order = item.order.unwrap_or(10) as f64;
            let mut factor = 1.0 / (1.0 + order.powf(1.15) * 0.28);
            if media_type == "tv" {
                let eps = item.episode_count.unwrap_or(1);
                factor *= if eps >= 10 { 2.2 } else if eps >= 4 { 1.3 } else { 0.35 };
            }
            factor
        }
    } else if !is_crew {
        0.25
    } else {
        let matches = item.department.as_deref() == Some(known_for_dept)
            || (known_for_dept == "Directing" && item.job.as_deref() == Some("Director"));
        if matches { 1.5 } else { 0.4 }
    };

    if dept_factor <= 0.0 {
        dept_factor = 0.01;
    }
    let base_signal = votes * 0.85 + pop * 35.0;
    let quality_boost = (rating / 6.5).clamp(0.7, 1.5);
    base_signal * dept_factor * quality_boost
}

fn build_person_payload(raw: TmdbPersonDetailsRaw) -> PersonPayload {
    use std::collections::HashMap;

    let known_for_dept = non_empty(raw.known_for_department).unwrap_or_else(|| "Acting".to_string());
    let credits_raw = raw.combined_credits;
    let mut merged: HashMap<(String, u64), (PersonCreditItem, f64)> = HashMap::new();

    let mut absorb = |items: Vec<TmdbPersonCreditRaw>, is_crew: bool| {
        for item in items {
            let mt = match item.media_type.as_deref() {
                Some("movie") => "movie",
                Some("tv") => "tv",
                _ => continue,
            };
            let title = non_empty(if mt == "tv" { item.name.clone().or(item.title.clone()) } else { item.title.clone().or(item.name.clone()) });
            let Some(title) = title else { continue };

            let score = score_credit(&item, is_crew, &known_for_dept, mt);
            let release_year = item
                .release_date
                .as_deref()
                .or(item.first_air_date.as_deref())
                .and_then(|d| d.split('-').next())
                .filter(|y| !y.is_empty())
                .map(str::to_string);
            let role_char = if !is_crew { non_empty(item.character) } else { None };
            let role_job = if is_crew { non_empty(item.job) } else { None };
            let poster = item.poster_path.as_deref().map(|p| poster_url(p, "w342"));
            let rating = item.vote_average.filter(|r| *r > 0.0);
            let votes = item.vote_count.unwrap_or(0);
            let pop = item.popularity.unwrap_or(0.0);

            merged
                .entry((mt.to_string(), item.id))
                .and_modify(|(existing, best_score)| {
                    if existing.character.is_none() {
                        existing.character = role_char.clone();
                    }
                    if existing.job.is_none() {
                        existing.job = role_job.clone();
                    }
                    if score > *best_score {
                        *best_score = score;
                    }
                })
                .or_insert_with(|| {
                    (
                        PersonCreditItem {
                            id: item.id,
                            media_type: mt.to_string(),
                            title,
                            poster_path: poster,
                            release_year,
                            rating,
                            character: role_char,
                            job: role_job,
                            vote_count: votes,
                            popularity: pop,
                        },
                        score,
                    )
                });
        }
    };

    if let Some(c) = credits_raw {
        if let Some(cast) = c.cast {
            absorb(cast, false);
        }
        if let Some(crew) = c.crew {
            absorb(crew, true);
        }
    }

    let mut scored: Vec<(PersonCreditItem, f64)> = merged.into_values().collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    let known_for: Vec<PersonCreditItem> = scored
        .iter()
        .filter(|(c, s)| *s > 0.0 && c.poster_path.is_some())
        .take(8)
        .map(|(c, _)| c.clone())
        .collect();

    let mut credits: Vec<PersonCreditItem> = scored.into_iter().map(|(c, _)| c).collect();
    credits.sort_by(|a, b| {
        let ya = a.release_year.as_deref().unwrap_or("0000");
        let yb = b.release_year.as_deref().unwrap_or("0000");
        yb.cmp(ya).then_with(|| b.popularity.total_cmp(&a.popularity))
    });

    let ext = raw.external_ids.unwrap_or(TmdbPersonExternalIdsRaw {
        imdb_id: None,
        instagram_id: None,
        twitter_id: None,
        youtube_id: None,
        tiktok_id: None,
    });

    PersonPayload {
        id: raw.id,
        name: non_empty(raw.name).unwrap_or_default(),
        known_for_department: Some(known_for_dept),
        biography: non_empty(raw.biography),
        birthday: non_empty(raw.birthday),
        deathday: non_empty(raw.deathday),
        place_of_birth: non_empty(raw.place_of_birth),
        profile_path: raw.profile_path.as_deref().map(|p| profile_url(p, "h632")),
        also_known_as: raw
            .also_known_as
            .unwrap_or_default()
            .into_iter()
            .filter_map(|s| non_empty(Some(s)))
            .collect(),
        external_ids: PersonExternalIds {
            imdb_id: non_empty(ext.imdb_id),
            instagram_id: non_empty(ext.instagram_id),
            twitter_id: non_empty(ext.twitter_id),
            youtube_id: non_empty(ext.youtube_id),
            tiktok_id: non_empty(ext.tiktok_id),
        },
        known_for,
        credits,
    }
}

pub async fn fetch_person_details(id: u64) -> Result<PersonPayload, String> {
    let client = Client::new();
    let url = format!(
        "{}?language=en-US&append_to_response=combined_credits,external_ids",
        tmdb_url(&format!("/person/{}", id)),
    );
    let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("TMDB person {} failed ({}): {}", id, status.as_u16(), body));
    }
    let raw: TmdbPersonDetailsRaw = resp.json().await.map_err(|e| e.to_string())?;
    Ok(build_person_payload(raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_person_payload_merges_cast_crew_and_ranks_known_for() {
        let raw = TmdbPersonDetailsRaw {
            id: 1136406,
            name: Some("Tom Holland".to_string()),
            known_for_department: Some("Acting".to_string()),
            biography: Some("Bio".to_string()),
            birthday: Some("1996-06-01".to_string()),
            deathday: None,
            place_of_birth: Some("London".to_string()),
            profile_path: Some("/portrait.jpg".to_string()),
            also_known_as: Some(vec!["Thomas Holland".to_string(), " ".to_string()]),
            external_ids: Some(TmdbPersonExternalIdsRaw {
                imdb_id: Some("nm4043618".to_string()),
                instagram_id: Some("".to_string()),
                twitter_id: Some("TomHolland1996".to_string()),
                youtube_id: None,
                tiktok_id: None,
            }),
            combined_credits: Some(TmdbPersonCombinedCreditsRaw {
                cast: Some(vec![
                    TmdbPersonCreditRaw {
                        id: 335787,
                        media_type: Some("movie".to_string()),
                        title: Some("Uncharted".to_string()),
                        name: None,
                        poster_path: Some("/uncharted.jpg".to_string()),
                        release_date: Some("2022-02-10".to_string()),
                        first_air_date: None,
                        vote_average: Some(6.8),
                        vote_count: Some(7388),
                        popularity: Some(14.0),
                        genre_ids: Some(vec![28, 12]),
                        character: Some("Nathan Drake".to_string()),
                        order: Some(0),
                        episode_count: None,
                        department: None,
                        job: None,
                    },
                    TmdbPersonCreditRaw {
                        id: 999999,
                        media_type: Some("tv".to_string()),
                        title: None,
                        name: Some("Late Night Talk".to_string()),
                        poster_path: Some("/talk.jpg".to_string()),
                        release_date: None,
                        first_air_date: Some("2023-01-01".to_string()),
                        vote_average: Some(7.0),
                        vote_count: Some(25000),
                        popularity: Some(50.0),
                        genre_ids: Some(vec![10767]),
                        character: Some("Self".to_string()),
                        order: Some(0),
                        episode_count: Some(1),
                        department: None,
                        job: None,
                    },
                ]),
                crew: Some(vec![TmdbPersonCreditRaw {
                    id: 335787,
                    media_type: Some("movie".to_string()),
                    title: Some("Uncharted".to_string()),
                    name: None,
                    poster_path: Some("/uncharted.jpg".to_string()),
                    release_date: Some("2022-02-10".to_string()),
                    first_air_date: None,
                    vote_average: Some(6.8),
                    vote_count: Some(7388),
                    popularity: Some(14.0),
                    genre_ids: Some(vec![28, 12]),
                    character: None,
                    order: None,
                    episode_count: None,
                    department: Some("Production".to_string()),
                    job: Some("Executive Producer".to_string()),
                }]),
            }),
        };

        let payload = build_person_payload(raw);
        assert_eq!(payload.known_for.len(), 1);
        assert_eq!(payload.known_for[0].title, "Uncharted");
        assert_eq!(payload.external_ids.instagram_id, None);
        assert_eq!(payload.also_known_as, vec!["Thomas Holland"]);
        let uncharted = payload.credits.iter().find(|c| c.id == 335787).unwrap();
        assert_eq!(uncharted.character.as_deref(), Some("Nathan Drake"));
        assert_eq!(uncharted.job.as_deref(), Some("Executive Producer"));
    }

    #[test]
    fn test_compile_time_injected_gateway_url() {
        let url = gateway_url();
        assert!(!url.is_empty(), "Gateway URL must be non-empty");
        assert!(url.starts_with("https://"), "Gateway URL must start with https://");
        assert!(!url.ends_with('/'), "Gateway URL must be trimmed of trailing slashes");
    }

    #[test]
    fn test_compile_time_injected_hmac_signature() {
        let sig = compute_signature("/test/path", 1700000000);
        assert_eq!(sig.len(), 64, "HMAC-SHA256 signature must be 64 hex characters");
    }

    #[test]
    fn test_extract_youtube_videos_filters_dedupes_and_sorts() {
        let raw = Some(TmdbVideosRaw {
            results: Some(vec![
                TmdbVideoRaw {
                    key: Some("clip1".into()),
                    name: Some("Behind the Scenes".into()),
                    site: Some("YouTube".into()),
                    video_type: Some("Clip".into()),
                    official: Some(true),
                    published_at: Some("2026-01-01T00:00:00Z".into()),
                },
                TmdbVideoRaw {
                    key: Some("vimeo1".into()),
                    name: Some("Vimeo Trailer".into()),
                    site: Some("Vimeo".into()),
                    video_type: Some("Trailer".into()),
                    official: Some(true),
                    published_at: None,
                },
                TmdbVideoRaw {
                    key: Some("trl_unofficial".into()),
                    name: Some("Unofficial Trailer".into()),
                    site: Some("YouTube".into()),
                    video_type: Some("Trailer".into()),
                    official: Some(false),
                    published_at: Some("2026-02-01T00:00:00Z".into()),
                },
                TmdbVideoRaw {
                    key: Some("trl_official".into()),
                    name: Some("Official Trailer".into()),
                    site: Some("YouTube".into()),
                    video_type: Some("Trailer".into()),
                    official: Some(true),
                    published_at: Some("2026-01-15T00:00:00Z".into()),
                },
                TmdbVideoRaw {
                    key: Some("trl_official".into()),
                    name: Some("Duplicate Official Trailer".into()),
                    site: Some("YouTube".into()),
                    video_type: Some("Trailer".into()),
                    official: Some(true),
                    published_at: Some("2026-01-15T00:00:00Z".into()),
                },
            ]),
        });

        let videos = extract_youtube_videos(raw);
        let keys: Vec<&str> = videos.iter().map(|v| v.key.as_str()).collect();
        assert_eq!(keys, vec!["trl_official", "trl_unofficial"]);
    }
}

