// ============================================================================
// Delulu Shell Lib - Type Definitions
// Multiplatform contracts for Core IPC, Engine Feeds, Playback & Deep-linking
// ============================================================================

// ── Platform & Runtime Session ──────────────────────────────────────────────

export interface CoreSession {
    port: number;
    token: string | null;
    api_version: string;
    mode: string;
    http_url: string;
    ws_url: string;
    already_running: boolean;
    is_online?: boolean;
}

// ── Auth & Account ──────────────────────────────────────────────────────────

export type AccountType = 'local' | 'cloud';

export interface Account {
    id: string;
    account_type: AccountType;
    email: string | null;
    display_name: string | null;
    profile_count?: number;
    is_active?: boolean;
    created_at?: string | number;
    updated_at?: string | number;
}

export type AccountInfo = Account;

export interface AccountResponse {
    ok: boolean;
    has_account?: boolean;
    profile_count?: number;
    max_profiles?: number;
    setup_complete?: boolean;
    account: Account | null;
    [key: string]: unknown;
}

export type AccountStatusResponse = AccountResponse;

export interface OAuthUrlResponse {
    provider: string;
    url: string;
}

// ── Profile Management ──────────────────────────────────────────────────────

export interface Profile {
    id: string;
    account_id?: string;
    name: string;
    avatar_seed?: string | null;
    avatarSeed?: string | null;
    has_pin?: boolean;
    hasPin?: boolean;
    is_root?: boolean;
    is_locked?: boolean;
    preferred_audio_lang?: string | null;
    preferred_sub_lang?: string | null;
    created_at?: string | number;
    updated_at?: string | number;
}

export type CoreProfile = Profile;

export interface ProfileListResponse {
    ok: boolean;
    profiles: Profile[];
    [key: string]: unknown;
}

export interface ProfileSingleResponse {
    ok: boolean;
    profile: Profile;
    profile_token?: string;
    session_lifetime?: string;
    lease?: unknown;
    [key: string]: unknown;
}

export type ProfileSelectResponse = ProfileSingleResponse;

// ── Profile Preferences ─────────────────────────────────────────────────────

export type PreferredResolution = '4k' | '1440p' | '1080p' | '720p' | '480p' | '360p';
export type PreferredStreamType = 'auto' | 'http' | 'torrent';
export type ResolutionFallbackMode = 'lower' | 'higher';

export interface ProfilePreferences {
    preferred_audio_lang: string;
    preferred_sub_lang: string;
    auto_load_subtitles: boolean;
    sub_size: string;
    sub_color: string;
    sub_outline_color: string;
    show_discord_activity: boolean;
    preferred_resolution: PreferredResolution;
    preferred_stream_type: PreferredStreamType;
    auto_play_source: boolean;
    resolution_fallback_mode: ResolutionFallbackMode;
    dead_torrent_guard: boolean;
    torrent_min_seeders: number;
    autoplay_next_episode: boolean;
    prefetch_next_episode: boolean;
    next_episode_toast: boolean;
}

export type UpdatePreferencesPayload = Partial<ProfilePreferences>;

export interface PreferencesResponse {
    ok: boolean;
    preferences: ProfilePreferences;
    [key: string]: unknown;
}

// ── Device-Local Engine Settings (/api/v1/engine/settings) ──────────────────

export interface EngineSettings {
    cacheRoot: string;
    cacheSize: number;
    btMaxConnections: number;
    btRequestTimeout: number;
    btDownloadSpeedSoftLimit: number;
    btDownloadSpeedHardLimit: number;
    btMinPeersForStable: number;
    btUseUtp: boolean;
    isOptimized?: boolean;
    engineIdleTimeoutSecs?: number;
    buffer?: number;
    storageMemoryCache?: number;
}

export type UpdateEngineSettingsPayload = Partial<{
    cacheRoot: string;
    cacheSize: number;
    btMaxConnections: number;
    btRequestTimeout: number;
    btDownloadSpeedSoftLimit: number;
    btDownloadSpeedHardLimit: number;
    btMinPeersForStable: number;
    btUseUtp: boolean;
    resetBtDefaults: boolean;
}>;

export interface EngineSettingsResponse {
    ok: boolean;
    settings: EngineSettings;
    [key: string]: unknown;
}

export interface TorrentStats {
    info_hash: string;
    file_idx: number;
    status: string;
    peers: number;
    download_speed_bps: number;
    upload_speed_bps: number;
    downloaded_bytes: number;
    total_bytes: number | null;
    progress_percent: number;
}

// ── Player Engine & Playback Config ─────────────────────────────────────────

export interface AudioDevice {
    name: string;
    description: string;
}

export interface PlayerConfig {
    hardware_decoding?: boolean;
    nvidia_gpu_processing?: boolean;
    surround_sound?: boolean;
    playback_buffer?: string;
    seek_time_seconds?: number;
    sub_size?: string;
    sub_color?: string;
    sub_outline_color?: string;
}

export interface PlaybackTimePayload {
    position: number;
    duration: number;
    buffered?: number;
}

export interface PlaybackStatePayload {
    is_playing: boolean;
    is_buffering: boolean;
    volume: number;
}

export interface VideoReadyPayload {
    ready: boolean;
}

export interface PlaybackEndedPayload {
    reason: string;
}

export interface MediaChapter {
    title: string;
    time: number;
}

export interface EmbeddedSubtitleTrack {
    id: number;
    title: string;
    lang: string;
    codec: string;
    isDefault?: boolean;
    isForced?: boolean;
}

export interface AudioTrackItem {
    id: number;
    title: string;
    lang: string;
    codec: string;
    channels?: number | null;
    isDefault?: boolean;
    is_default?: boolean;
    selected?: boolean;
}

export interface VideoTrackItem {
    id: number;
    title: string;
    codec: string;
    width?: number | null;
    height?: number | null;
    bitrate?: number | null;
    selected?: boolean;
}

export interface StreamMetadataPayload {
    chapters?: MediaChapter[];
    embeddedSubtitles?: EmbeddedSubtitleTrack[];
    embedded_subtitles?: EmbeddedSubtitleTrack[];
    audioTracks?: AudioTrackItem[];
    audio_tracks?: AudioTrackItem[];
    videoTracks?: VideoTrackItem[];
    video_tracks?: VideoTrackItem[];
    videoW?: number;
    videoH?: number;
    videoCodec?: string;
    audioCodec?: string;
    audioChannels?: string;
    pixelFormat?: string;
    colorGamma?: string;
    colorPrimaries?: string;
    colorMatrix?: string;
    fps?: number;
    audioNormalized?: boolean;
    audio_normalized?: boolean;
    video_w?: number;
    video_h?: number;
    video_codec?: string;
    audio_codec?: string;
    audio_channels?: string;
    pixel_format?: string;
    color_gamma?: string;
    color_primaries?: string;
    color_matrix?: string;
}

// ── Playback & Streaming ────────────────────────────────────────────────────

export interface StreamItem {
    name: string;
    title?: string;
    url?: string;
    info_hash?: string;
    file_idx?: number;
    quality?: string;
    behavior_hints?: Record<string, unknown>;
    addon_name?: string;
    playback_url?: string;
    stream_type?: string;
    seeders?: number;
    resolution?: string;
    media_format?: string;
    codec?: string;
    hdr_format?: string;
    audio_format?: string;
    audio_languages?: string[];
    size_gb?: number;
    formatted_size?: string;
}

export interface StreamResolutionResponse {
    ok?: boolean;
    streams: StreamItem[];
    degraded?: boolean;
    error?: string | null;
}

export interface SubtitleItem {
    id: string;
    source: string;
    url: string;
    lang_code: string;
    language: string;
    title: string;
    format: string;
}

export interface SubtitleResolutionResponse {
    ok?: boolean;
    subtitles: SubtitleItem[];
}

export interface ContinueWatchingPayload {
    tmdb_id: number;
    media_type: 'movie' | 'tv' | string;
    season_number?: number | null;
    episode_number?: number | null;
    current_time_sec: number;
    duration_sec: number;
    progress_percentage?: number | null;
}

export interface ContinueWatchingRecord {
    id: number;
    profile_id: string;
    tmdb_id: number;
    media_type: 'movie' | 'tv';
    season_number: number;
    episode_number: number;
    current_time_sec: number;
    duration_sec: number;
    progress_percentage: number;
    updated_at: number;
}

// ── Library & Watch History ─────────────────────────────────────────────────

export interface LibraryItem {
    id: string;
    profile_id: string;
    media_type: 'movie' | 'tv' | string;
    tmdb_id: string;
    created_at: number;
}

export interface WatchedHistoryItem {
    id: number | string;
    profile_id: string;
    media_type: 'movie' | 'tv' | string;
    tmdb_id: number | string;
    season_number?: number | null;
    episode_number?: number | null;
    completed?: boolean;
    up_next_dismissed?: boolean;
    watched_at: number;
}

export interface MarkWatchedPayload {
    media_type: 'movie' | 'tv' | string;
    tmdb_id: string;
    season_number?: number | null;
    episode_number?: number | null;
}

export interface LibraryStatusResponse {
    ok?: boolean;
    in_watchlist: boolean;
    is_favorite: boolean;
    is_watched: boolean;
}

export interface WatchedItemKey {
    season?: number;
    episode?: number;
}

export interface WatchedMetaHierarchy {
    title_watched: boolean;
    seasons: number[];
    episodes: Record<string, number[]>;
}

export interface MetaStatus {
    ok?: boolean;
    media_type: 'movie' | 'tv';
    tmdb_id: number;
    in_watchlist: boolean;
    is_favorite: boolean;
    watched: WatchedMetaHierarchy;
}

export interface BatchMetaItemStatus {
    in_watchlist: boolean;
    is_favorite: boolean;
}

export interface BatchMetaStatusResponse {
    ok?: boolean;
    statuses: Record<string, BatchMetaItemStatus>;
}

export interface WatchedMutationRequest {
    media_type: 'movie' | 'tv';
    tmdb_id: number;
    action: 'mark' | 'unmark';
    items: WatchedItemKey[];
}

export interface LibraryIdsResponse {
    ok?: boolean;
    watchlist: string[];
    favorites: string[];
    watched?: string[];
}

// ── Meta Slices (Ratings) ───────────────────────────────────────────────────

export type TomatometerState = 'rotten' | 'fresh' | 'certified_fresh';
export type PopcornmeterState = 'tipped' | 'full' | 'verified_hot';

export interface TomatometerRating {
    score: number;
    state: TomatometerState;
}

export interface PopcornmeterRating {
    score: number;
    state: PopcornmeterState;
}

export interface MetaSliceQueryItem {
    media_type: 'movie' | 'tv';
    tmdb_id: number;
    s?: number;
}

export interface MetaRatingResultItem {
    media_type: 'movie' | 'tv';
    tmdb_id: number;
    s?: number | null;
    imdb_id?: string | null;
    overall_imdb_rating?: number | null;
    episode_imdb_ratings?: Record<number, number> | null;
    tomatometer?: TomatometerRating | null;
    popcornmeter?: PopcornmeterRating | null;
    metacritic_score?: number | null;
}

export interface MetaRatingsResponse {
    ok: boolean;
    count: number;
    results: MetaRatingResultItem[];
}

// ── Addons & Catalog ────────────────────────────────────────────────────────

export type AddonType = 'local' | 'http' | 'js' | 'stremio';

export interface CatalogItemStatus {
    uid: string;
    id: string;
    name: string;
    version: string;
    addon_type: AddonType;
    type?: AddonType;
    description: string;
    publisher: string;
    manifest_url: string;
    logo?: string | null;
    is_installed: boolean;
    installed_version?: string | null;
    update_available: boolean;
    is_authorized?: boolean | null;
    api_key_required?: boolean | null;
    api_key_page_url?: string | null;
}

export interface CatalogResponse {
    ok: boolean;
    type?: AddonType;
    items?: CatalogItemStatus[];
    catalog: CatalogItemStatus[];
    total?: number;
    limit?: number;
    offset?: number;
    page?: number;
    total_pages?: number;
    has_more?: boolean;
}

export interface InstalledAddonItem {
    uid: string;
    addon_id: string;
    addon_type: AddonType;
    type?: AddonType;
    name: string;
    version: string;
    base_url?: string | null;
    is_enabled: boolean;
    is_installed: boolean;
    has_meta_capability: boolean;
    has_direct_stream_capability: boolean;
    has_torrent_capability: boolean;
    has_subtitle_capability: boolean;
    capabilities: string[];
    api_key_required: boolean;
    api_key_page_url?: string | null;
    is_authorized: boolean;
    api_key_status?: string | null;
    description?: string | null;
    logo?: string | null;
    manifest_url?: string | null;
    available_version?: string | null;
    update_available?: boolean;
    installed_at: number;
    updated_at: number;
}

export interface InstalledAddonsResponse {
    ok: boolean;
    filter?: AddonType | null;
    items?: InstalledAddonItem[];
    addons: InstalledAddonItem[];
    total?: number;
    limit?: number;
    offset?: number;
    page?: number;
    total_pages?: number;
    has_more?: boolean;
}

export interface AddonUpdateInfo {
    uid: string;
    addon_id: string;
    type: AddonType;
    current_version: string;
    available_version?: string | null;
    update_available: boolean;
}

export interface AddonUpdatesCheckResponse {
    ok: boolean;
    updates: AddonUpdateInfo[];
    checked_at: number;
}

export interface AddonActionResponse {
    ok: boolean;
    action?: string;
    addon_id?: string;
    version?: string;
    message?: string;
    addon?: InstalledAddonItem;
}

export interface AddonHealthResponse {
    ok: boolean;
    addon_id: string;
    name: string;
    version: string;
    status: string;
}

export interface AddonApiKeyVerifyResponse {
    ok: boolean;
    valid: boolean;
    message?: string;
}

export interface AddonManifest {
    id: string;
    name: string;
    version: string;
    description?: string;
    types?: string[];
    catalogs?: unknown[];
    resources?: unknown[];
}

export interface InstalledAddon {
    transport_url: string;
    manifest: AddonManifest;
}

// ── Deep-Linking ────────────────────────────────────────────────────────────

export type DeepLinkPayload =
    | {
          kind: 'AuthCallback';
          payload: {
              raw_url: string;
              code?: string | null;
              state?: string | null;
              token_hash?: string | null;
              /** Verification branch for token-hash confirmation links (signup / email / ...). */
              auth_type?: string | null;
          };
      }
    | {
          kind: 'AddonInstall';
          payload: {
              raw_url: string;
              manifest_url: string;
          };
      }
    | {
          kind: 'Unknown';
          payload: {
              raw_url: string;
          };
      };

export interface DeepLinkAuthEventPayload {
    raw_url: string;
    code?: string | null;
    state?: string | null;
    token_hash?: string | null;
    /** Serialized key is `type` (matches the Rust-side serde rename). */
    type?: string | null;
}

export interface DeepLinkAddonInstallEventPayload {
    raw_url: string;
    manifest_url: string;
}

// ── TMDB & Layout Engine Models ─────────────────────────────────────────────

export interface MediaCard {
    id: number;
    title: string;
    poster_path: string | null;
    backdrop_path: string | null;
    media_type: 'movie' | 'tv';
    release_year: string | null;
    rating: number | null;
    overview: string | null;
    genres: string[];
    logo_url?: string | null;
}

export interface HeroItem {
    id: number;
    title: string;
    overview: string;
    backdrop_path: string | null;
    poster_path: string | null;
    media_type: 'movie' | 'tv';
    release_year: string | null;
    rating: number | null;
    genres: string[];
    logo_url?: string | null;
}

export interface SectionRow {
    id: string;
    title: string;
    reason: string | null;
    items: MediaCard[];
}

export interface HomeFeed {
    hero_items: HeroItem[];
    whats_burning: MediaCard[];
    trending: MediaCard[];
    mood_rows: SectionRow[];
    popular_movies: MediaCard[];
    popular_tv: MediaCard[];
    top_rated: MediaCard[];
    continue_watching: MediaCard[];
}

export interface BrowseFeed {
    featured_heroes: HeroItem[];
    items: MediaCard[];
    page: number;
    total_pages: number;
    mood_rows: SectionRow[];
}

export interface CastMember {
    id: number;
    name: string;
    character: string | null;
    profile_path: string | null;
}

export interface EpisodeItem {
    id: number;
    episode_number: number;
    season_number: number;
    name: string;
    overview: string | null;
    still_path: string | null;
    runtime: number | null;
    air_date: string | null;
    rating?: number | null;
}

export interface SeasonItem {
    id: number;
    season_number: number;
    name: string;
    episode_count: number;
    poster_path: string | null;
    episodes: EpisodeItem[];
}

export interface VideoItem {
    key: string;
    name: string;
    video_type: string;
    official: boolean;
    published_at?: string | null;
}

export interface DetailsPayload {
    id: number;
    title: string;
    media_type: 'movie' | 'tv';
    overview: string | null;
    backdrop_path: string | null;
    poster_path: string | null;
    release_year: string | null;
    rating: number | null;
    genres: string[];
    runtime: number | null;
    cast: CastMember[];
    seasons: SeasonItem[] | null;
    similar: MediaCard[];
    logo_url?: string | null;
    tagline?: string | null;
    original_language?: string | null;
    videos?: VideoItem[];
}

export interface PersonExternalIds {
    imdb_id: string | null;
    instagram_id: string | null;
    twitter_id: string | null;
    youtube_id: string | null;
    tiktok_id: string | null;
}

export interface PersonCreditItem {
    id: number;
    media_type: 'movie' | 'tv';
    title: string;
    poster_path: string | null;
    release_year: string | null;
    rating: number | null;
    character: string | null;
    job: string | null;
    vote_count: number;
    popularity: number;
}

export interface PersonPayload {
    id: number;
    name: string;
    known_for_department: string | null;
    biography: string | null;
    birthday: string | null;
    deathday: string | null;
    place_of_birth: string | null;
    profile_path: string | null;
    also_known_as: string[];
    external_ids: PersonExternalIds;
    known_for: PersonCreditItem[];
    credits: PersonCreditItem[];
}

export interface PlayerMetaPayload {
    id: number;
    media_type: 'movie' | 'tv';
    title: string;
    original_language?: string | null;
    episode_name?: string | null;
    logo_url?: string | null;
    backdrop_url?: string | null;
    poster_path?: string | null;
    release_year?: string | null;
    seasons?: SeasonItem[] | null;
    episodes?: EpisodeItem[] | null;
}

export interface SearchCard extends Omit<MediaCard, 'media_type'> {
    media_type: 'movie' | 'tv' | 'person';
}

export type SearchResult =
    | { type: 'DirectTarget'; payload: { target_type: string; uri: string } }
    | { type: 'Catalog'; payload: { items: SearchCard[] } };
