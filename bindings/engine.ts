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
    HomeFeed,
    MediaCard,
    OAuthUrlResponse,
    PersonPayload,
    PlayerMetaPayload,
    ProfileListResponse,
    ProfileSingleResponse,
    SearchResult,
} from './types';

export const engineApi = {
    /**
     * Retrieve aggregated Home feed (Hero slides, Trending, Burning, Mood rows, Popular).
     */
    getHomeFeed: (): Promise<HomeFeed> => callPlugin<HomeFeed>('get_home_feed'),

    getTrailerKeys: (items: Array<{ media_type: string; tmdb_id: number }>): Promise<Array<{ media_type: string; tmdb_id: number; video_id: string | null }>> =>
        callPlugin('get_trailer_keys', { items }),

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
     * Retrieve profile details, social IDs, Known For highlights, and full credits for a person.
     */
    getPersonFeed: (id: number): Promise<PersonPayload> =>
        callPlugin<PersonPayload>('get_person_feed', { id }),

    /**
     * Retrieve hydrated playback metadata (title, original language, episode name, logo, backdrop)
     * directly from L1/L2 caches or TMDB in a single unified call.
     */
    getPlayerMeta: (
        mediaType: 'movie' | 'tv' | string,
        id: number,
        seasonNumber?: number,
        episodeNumber?: number
    ): Promise<PlayerMetaPayload> =>
        callPlugin<PlayerMetaPayload>('get_player_meta', {
            media_type: mediaType,
            id,
            season_number: seasonNumber,
            episode_number: episodeNumber,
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
    getRandomFeed: (refresh?: boolean): Promise<MediaCard[]> =>
        callPlugin<MediaCard[]>('get_random_feed', { refresh }),

    /**
     * Search TMDB catalog or resolve direct IMDb/URI targets.
     */
    searchCatalog: (query: string, mediaType?: 'all' | 'movie' | 'tv' | 'person'): Promise<SearchResult> =>
        callPlugin<SearchResult>('search_catalog', { query, media_type: mediaType }),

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

    logoutAccount: (): Promise<void> =>
        coreApi.auth.logout(),
};
