// ============================================================================
// Delulu Shell Lib - Type Definitions
// Multiplatform contracts for Core IPC, Engine Feeds, Playback & Deep-linking
// ============================================================================

// ── Platform & Runtime Session ──────────────────────────────────────────────

export interface CoreSession {
    port: number;
    http_url: string;
    token: string | null;
    pid: number | null;
}

// ── Auth & Account ──────────────────────────────────────────────────────────

export type AccountType = 'local' | 'cloud';

export interface Account {
    id: string;
    account_type: AccountType;
    email: string | null;
    display_name: string | null;
    profile_count?: number;
    created_at?: string | number;
    updated_at?: string | number;
}

export type AccountInfo = Account;

export interface AccountResponse {
    ok: boolean;
    has_account?: boolean;
    profile_count?: number;
    account: Account | null;
    [key: string]: unknown;
}

export interface DeviceIdentity {
    device_id: string;
    device_label: string;
    platform: string;
}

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
    [key: string]: unknown;
}

export type ProfileSelectResponse = ProfileSingleResponse;

// ── Playback & Streaming ────────────────────────────────────────────────────

export interface StreamItem {
    name: string;
    title?: string;
    url?: string;
    info_hash?: string;
    file_idx?: number;
    quality?: string;
    behavior_hints?: Record<string, unknown>;
}

export interface StreamResolutionResponse {
    ok?: boolean;
    streams: StreamItem[];
}

export interface ContinueWatchingPayload {
    item_id: string;
    media_type: 'movie' | 'tv' | string;
    title: string;
    poster_path: string | null;
    backdrop_path: string | null;
    season_number?: number | null;
    episode_number?: number | null;
    position_seconds: number;
    duration_seconds: number;
    completed: boolean;
    updated_at?: string;
}

// ── Addons ──────────────────────────────────────────────────────────────────

export interface InstalledAddon {
    transport_url: string;
    manifest: {
        id: string;
        name: string;
        version: string;
        description?: string;
        types?: string[];
        catalogs?: unknown[];
        resources?: unknown[];
    };
}

// ── Deep-Linking ────────────────────────────────────────────────────────────

export interface DeepLinkPayload {
    raw_url: string;
    route: string;
    code?: string | null;
    state?: string | null;
    params: Record<string, string>;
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
    imdb_rating?: number | null;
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
    imdb_rating?: number | null;
}

export interface HeroMeta {
    logo_url: string | null;
    imdb_rating: number | string | null;
    trailer_url: string | null;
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
}

export interface SeasonItem {
    id: number;
    season_number: number;
    name: string;
    episode_count: number;
    poster_path: string | null;
    episodes: EpisodeItem[];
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
    imdb_rating?: number | null;
    imdb_id?: string | null;
}

export type SearchResult =
    | { type: 'DirectTarget'; payload: { target_type: string; uri: string } }
    | { type: 'Catalog'; payload: { items: MediaCard[] } };
