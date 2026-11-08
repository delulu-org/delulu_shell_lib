// ============================================================================
// Delulu Shell Lib - Core API Client
// Typed domain-driven bindings aligned with Core REST API endpoints
// ============================================================================

import { callPlugin } from './ipc';
import type {
    AccountResponse,
    BatchMetaStatusResponse,
    CoreSession,
    InstalledAddon,
    LibraryIdsResponse,
    LibraryItem,
    LibraryStatusResponse,
    MarkWatchedPayload,
    MediaCard,
    MetaStatus,
    OAuthUrlResponse,
    ProfileListResponse,
    ProfilePreferences,
    ProfileSingleResponse,
    StreamResolutionResponse,
    ContinueWatchingPayload,
    UpdatePreferencesPayload,
    WatchedHistoryItem,
    WatchedMutationRequest,
} from './types';

export const coreApi = {
    // ── Session ─────────────────────────────────────────────────────────────
    session: {
        get: (): Promise<CoreSession> => callPlugin<CoreSession>('get_core_session'),
    },

    // ── Auth & Account (/api/v1/account, /api/v1/auth/...) ──────────────────
    auth: {
        getAccount: (): Promise<AccountResponse> => callPlugin<AccountResponse>('account_get'),

        createLocalAccount: (displayName?: string): Promise<AccountResponse> =>
            callPlugin<AccountResponse>('account_create_local', { display_name: displayName }),

        cloudSignup: (email: string, password: string): Promise<AccountResponse> =>
            callPlugin<AccountResponse>('auth_cloud_signup', { email, password }),

        cloudLogin: (email: string, password: string): Promise<AccountResponse> =>
            callPlugin<AccountResponse>('auth_cloud_login', { email, password }),

        cloudOAuthUrl: (provider: 'github' | 'discord' | string): Promise<OAuthUrlResponse> =>
            callPlugin<OAuthUrlResponse>('auth_cloud_oauth_url', { provider }),

        cloudCallback: (params: { url?: string; code?: string; state?: string; token_hash?: string; type?: string }): Promise<AccountResponse> =>
            callPlugin<AccountResponse>('auth_cloud_callback', {
                url: params.url,
                code: params.code,
                state: params.state,
                token_hash: params.token_hash,
                auth_type: params.type,
            }),

        deleteAccount: (): Promise<void> => callPlugin<void>('account_delete'),

        logout: (): Promise<void> => callPlugin<void>('auth_logout'),
    },

    // ── Profiles (/api/v1/profiles, /api/v1/profiles/setup, /api/v1/profiles/{id})
    profiles: {
        list: (): Promise<ProfileListResponse> => callPlugin<ProfileListResponse>('profiles_list'),

        create: (name: string, avatarSeed?: string, pin?: string): Promise<ProfileSingleResponse> =>
            callPlugin<ProfileSingleResponse>('profiles_create', {
                name,
                avatar_seed: avatarSeed,
                pin,
            }),

        /** Root/onboarding profile setup (/api/v1/profiles/setup) */
        setup: (name: string, avatarSeed?: string, pin?: string): Promise<ProfileSingleResponse> =>
            callPlugin<ProfileSingleResponse>('profiles_setup', {
                name,
                avatar_seed: avatarSeed,
                pin,
            }),

        /** @deprecated Alias for setup() */
        setupLocalOnboarding: (name: string, avatarSeed?: string, pin?: string): Promise<ProfileSingleResponse> =>
            coreApi.profiles.setup(name, avatarSeed, pin),

        select: (profileId: string, pin?: string): Promise<ProfileSingleResponse> =>
            callPlugin<ProfileSingleResponse>('profiles_select', {
                profile_id: profileId,
                pin,
            }),

        update: (profileId: string, name?: string, avatarSeed?: string, pin?: string): Promise<ProfileSingleResponse> =>
            callPlugin<ProfileSingleResponse>('profiles_update', {
                profile_id: profileId,
                name,
                avatar_seed: avatarSeed,
                pin,
            }),

        delete: (profileId: string, pin?: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('profiles_delete', {
                profile_id: profileId,
                pin,
            }),

        setPin: (profileId: string, pin?: string, currentPin?: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('profiles_set_pin', {
                profile_id: profileId,
                pin,
                current_pin: currentPin,
            }),

        heartbeat: (profileId: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('profiles_heartbeat', {
                profile_id: profileId,
            }),

        release: (profileId: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('profiles_release', {
                profile_id: profileId,
            }),
    },

    // ── Preferences (/api/v1/profile/preferences) ───────────────────────────
    preferences: {
        get: (): Promise<ProfilePreferences> => callPlugin<ProfilePreferences>('preferences_get'),

        update: (payload: UpdatePreferencesPayload): Promise<ProfilePreferences> =>
            callPlugin<ProfilePreferences>('preferences_update', { payload }),
    },

    // ── Playback & Streams (/api/v1/streams, /api/v1/continue-watching) ─────
    playback: {
        resolveStreams: (mediaType: 'movie' | 'tv' | string, id: string): Promise<StreamResolutionResponse> =>
            callPlugin<StreamResolutionResponse>('streams_resolve', {
                media_type: mediaType,
                id,
            }),

        getContinueWatching: (): Promise<ContinueWatchingPayload[]> =>
            callPlugin<ContinueWatchingPayload[]>('continue_watching_get'),

        saveContinueWatching: (payload: ContinueWatchingPayload): Promise<void> =>
            callPlugin<void>('continue_watching_save', { payload }),

        deleteContinueWatching: (mediaType: 'movie' | 'tv' | string, tmdbId: string): Promise<void> =>
            callPlugin<void>('continue_watching_delete', {
                media_type: mediaType,
                tmdb_id: tmdbId,
            }),
    },

    // ── Library (/api/v1/watchlist, /api/v1/favorites, /api/v1/watched) ─────
    library: {
        getWatchlist: (): Promise<{ ok: boolean; items: LibraryItem[] }> =>
            callPlugin<{ ok: boolean; items: LibraryItem[] }>('watchlist_get'),

        addToWatchlist: (mediaType: 'movie' | 'tv' | string, tmdbId: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('watchlist_add', {
                media_type: mediaType,
                tmdb_id: tmdbId,
            }),

        removeFromWatchlist: (mediaType: 'movie' | 'tv' | string, tmdbId: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('watchlist_remove', {
                media_type: mediaType,
                tmdb_id: tmdbId,
            }),

        checkWatchlist: (mediaType: 'movie' | 'tv' | string, tmdbId: string): Promise<{ ok: boolean; in_watchlist: boolean }> =>
            callPlugin<{ ok: boolean; in_watchlist: boolean }>('watchlist_check', {
                media_type: mediaType,
                tmdb_id: tmdbId,
            }),

        getFavorites: (): Promise<{ ok: boolean; items: LibraryItem[] }> =>
            callPlugin<{ ok: boolean; items: LibraryItem[] }>('favorites_get'),

        addToFavorites: (mediaType: 'movie' | 'tv' | string, tmdbId: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('favorites_add', {
                media_type: mediaType,
                tmdb_id: tmdbId,
            }),

        removeFromFavorites: (mediaType: 'movie' | 'tv' | string, tmdbId: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('favorites_remove', {
                media_type: mediaType,
                tmdb_id: tmdbId,
            }),

        checkFavorites: (mediaType: 'movie' | 'tv' | string, tmdbId: string): Promise<{ ok: boolean; is_favorite: boolean }> =>
            callPlugin<{ ok: boolean; is_favorite: boolean }>('favorites_check', {
                media_type: mediaType,
                tmdb_id: tmdbId,
            }),

        getWatchedHistory: (): Promise<{ ok: boolean; items: WatchedHistoryItem[] }> =>
            callPlugin<{ ok: boolean; items: WatchedHistoryItem[] }>('watched_get_history'),

        markWatched: (payload: MarkWatchedPayload): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('watched_mark', { payload }),

        removeWatched: (mediaType: 'movie' | 'tv' | string, tmdbId: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('watched_remove', {
                media_type: mediaType,
                tmdb_id: tmdbId,
            }),

        getStatus: (mediaType: 'movie' | 'tv' | string, tmdbId: string): Promise<LibraryStatusResponse> =>
            callPlugin<LibraryStatusResponse>('library_get_status', {
                media_type: mediaType,
                tmdb_id: tmdbId,
            }),

        getIds: (): Promise<LibraryIdsResponse> =>
            callPlugin<LibraryIdsResponse>('library_get_ids'),

        getAllCards: (limit?: number, offset?: number): Promise<{ watchlist: MediaCard[]; favorites: MediaCard[] }> =>
            callPlugin<{ watchlist: MediaCard[]; favorites: MediaCard[] }>('library_get_all_cards', { limit, offset }),

        getWatchlistCards: (limit?: number, offset?: number): Promise<MediaCard[]> =>
            callPlugin<MediaCard[]>('library_get_watchlist_cards', { limit, offset }),

        getFavoritesCards: (limit?: number, offset?: number): Promise<MediaCard[]> =>
            callPlugin<MediaCard[]>('library_get_favorites_cards', { limit, offset }),

        getMetaStatus: (mediaType: 'movie' | 'tv' | string, tmdbId: string | number): Promise<MetaStatus> =>
            callPlugin<MetaStatus>('meta_status_get', {
                media_type: mediaType,
                tmdb_id: String(tmdbId),
            }),

        getBatchMetaStatus: (keys: string[]): Promise<BatchMetaStatusResponse> =>
            callPlugin<BatchMetaStatusResponse>('meta_status_get_batch', {
                keys,
            }),

        mutateWatched: (payload: WatchedMutationRequest): Promise<{ ok: boolean; action: string; count: number }> =>
            callPlugin<{ ok: boolean; action: string; count: number }>('watched_mutate', {
                payload,
            }),
    },

    // ── Addons (/api/v1/addons) ─────────────────────────────────────────────
    addons: {
        listInstalled: (): Promise<{ ok: boolean; addons: InstalledAddon[] }> =>
            callPlugin<{ ok: boolean; addons: InstalledAddon[] }>('addons_list'),

        install: (manifestUrl: string): Promise<{ ok: boolean; addon: InstalledAddon }> =>
            callPlugin<{ ok: boolean; addon: InstalledAddon }>('addons_install', {
                manifest_url: manifestUrl,
            }),

        customInstall: (manifestUrl: string, force = false): Promise<{ ok: boolean; addon: InstalledAddon }> =>
            callPlugin<{ ok: boolean; addon: InstalledAddon }>('addons_custom_install', {
                manifest_url: manifestUrl,
                force,
            }),
    },
};
