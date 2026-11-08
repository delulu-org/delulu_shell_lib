// ============================================================================
// Delulu Shell Lib - Engine API Client
// Layout feeds, TMDB caching, search, and catalog metadata
// ============================================================================

import { callPlugin } from './ipc';
import { coreApi } from './core';
import type {
    AccountResponse,
    BrowseFeed,
    DetailsPayload,
    EpisodeItem,
    HeroMeta,
    HomeFeed,
    MediaCard,
    OAuthUrlResponse,
    ProfileListResponse,
    ProfileSingleResponse,
    SearchResult,
} from './types';

export const engineApi = {
    /**
     * Retrieve aggregated Home feed (Hero slides, Trending, Burning, Mood rows, Popular).
     */
    getHomeFeed: (): Promise<HomeFeed> => callPlugin<HomeFeed>('get_home_feed'),

    /**
     * Retrieve paginated movies feed, optionally filtered by mood tag.
     */
    getMoviesFeed: (page = 1, mood?: string): Promise<BrowseFeed> =>
        callPlugin<BrowseFeed>('get_movies_feed', { page, mood }),

    /**
     * Retrieve paginated TV shows feed, optionally filtered by mood tag.
     */
    getTvFeed: (page = 1, mood?: string): Promise<BrowseFeed> =>
        callPlugin<BrowseFeed>('get_tv_feed', { page, mood }),

    /**
     * Retrieve full details, cast, similar items, and seasons for a movie or TV show.
     */
    getDetailsFeed: (mediaType: 'movie' | 'tv' | string, id: number): Promise<DetailsPayload> =>
        callPlugin<DetailsPayload>('get_details_feed', {
            media_type: mediaType,
            id,
        }),

    /**
     * Retrieve lightweight media card (poster, title, year, rating) using L1/L2 cache.
     */
    getMediaCard: (mediaType: 'movie' | 'tv' | string, id: number): Promise<MediaCard> =>
        callPlugin<MediaCard>('get_media_card', {
            media_type: mediaType,
            id,
        }),

    /**
     * Retrieve episodes for a specific TV show season.
     */
    getTvSeasonEpisodes: (tvId: number, seasonNumber: number): Promise<EpisodeItem[]> =>
        callPlugin<EpisodeItem[]>('get_tv_season_episodes', {
            tv_id: tvId,
            season_number: seasonNumber,
        }),

    /**
     * Retrieve random curated media cards for the "Feeling Lucky / Random" experience.
     */
    getRandomFeed: (): Promise<MediaCard[]> => callPlugin<MediaCard[]>('get_random_feed'),

    /**
     * Retrieve extended hero metadata (official logo URL, IMDb rating, and trailer).
     */
    getHeroMeta: (tmdbId: number, mediaType: 'movie' | 'tv' | string): Promise<HeroMeta> =>
        callPlugin<HeroMeta>('get_hero_meta', {
            tmdb_id: tmdbId,
            media_type: mediaType,
        }),

    /**
     * Fetch YouTube trailer video key for the specified title.
     */
    getTrailerVideo: (id: number, mediaType: 'movie' | 'tv' | string): Promise<string | null> =>
        callPlugin<string | null>('get_trailer_video', {
            id,
            media_type: mediaType,
        }),

    /**
     * Search TMDB catalog or resolve direct IMDb/URI targets.
     */
    searchCatalog: (query: string): Promise<SearchResult> =>
        callPlugin<SearchResult>('search_catalog', { query }),

    /**
     * Flush all cached layout feeds and metadata on the disk cache.
     */
    clearDiskCache: (): Promise<void> => callPlugin<void>('clear_disk_cache'),

    // ── Legacy Forwarders (Delegates to coreApi for ergonomic backward compatibility) ──

    /** @deprecated Use coreApi.auth.getAccount() instead */
    getAccount: (): Promise<AccountResponse> => coreApi.auth.getAccount(),

    /** @deprecated Use coreApi.profiles.setupLocalOnboarding() instead */
    setupLocalOnboarding: (name: string, avatarSeed?: string, pin?: string): Promise<ProfileSingleResponse> =>
        coreApi.profiles.setupLocalOnboarding(name, avatarSeed, pin),

    /** @deprecated Use coreApi.profiles.list() instead */
    listProfiles: (): Promise<ProfileListResponse> => coreApi.profiles.list(),

    /** @deprecated Use coreApi.profiles.select() instead */
    selectProfile: (profileId: string, pin?: string): Promise<ProfileSingleResponse> =>
        coreApi.profiles.select(profileId, pin),

    /** @deprecated Use coreApi.profiles.create() instead */
    createProfile: (name: string, avatarSeed?: string, pin?: string): Promise<ProfileSingleResponse> =>
        coreApi.profiles.create(name, avatarSeed, pin),

    /** @deprecated Use coreApi.profiles.update() instead */
    updateProfile: (profileId: string, name?: string, avatarSeed?: string, pin?: string): Promise<ProfileSingleResponse> =>
        coreApi.profiles.update(profileId, name, avatarSeed, pin),

    /** @deprecated Use coreApi.profiles.setPin() instead */
    setProfilePin: (profileId: string, pin?: string, currentPin?: string): Promise<{ ok: boolean }> =>
        coreApi.profiles.setPin(profileId, pin, currentPin),

    /** @deprecated Use coreApi.profiles.delete() instead */
    deleteProfile: (profileId: string, pin?: string): Promise<{ ok: boolean }> =>
        coreApi.profiles.delete(profileId, pin),

    /** @deprecated Use coreApi.profiles.release() instead */
    releaseProfile: (profileId: string): Promise<{ ok: boolean }> =>
        coreApi.profiles.release(profileId),

    // ── Cloud Authentication Forwarders ──

    /** Authenticate or register via Cloud */
    cloudSignup: (email: string, password: string): Promise<AccountResponse> =>
        coreApi.auth.cloudSignup(email, password),

    cloudLogin: (email: string, password: string): Promise<AccountResponse> =>
        coreApi.auth.cloudLogin(email, password),

    cloudOAuthUrl: (provider: 'github' | 'discord' | string): Promise<OAuthUrlResponse> =>
        coreApi.auth.cloudOAuthUrl(provider),

    cloudCallback: (params: { url?: string; code?: string; state?: string; token_hash?: string; type?: string }): Promise<AccountResponse> =>
        coreApi.auth.cloudCallback(params),

    deleteAccount: (): Promise<void> =>
        coreApi.auth.deleteAccount(),

    logoutAccount: (): Promise<void> =>
        coreApi.auth.logout(),
};
