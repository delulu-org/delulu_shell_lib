// ============================================================================
// Delulu Shell Lib - Core API Client
// Typed domain-driven bindings aligned with Core REST API endpoints
// ============================================================================

import { callPlugin, Channel } from './ipc';
import type {
    AccountResponse,
    BatchMetaStatusResponse,
    CoreSession,
    LibraryIdsResponse,
    LibraryStatusResponse,
    MarkWatchedPayload,
    MediaCard,
    MetaStatus,
    OAuthUrlResponse,
    ProfileListResponse,
    ProfilePreferences,
    PreferencesResponse,
    EngineSettings,
    EngineSettingsResponse,
    UpdateEngineSettingsPayload,
    TorrentStats,
    ProfileSingleResponse,
    StreamResolutionResponse,
    StreamItem,
    SubtitleResolutionResponse,
    SubtitleItem,
    ContinueWatchingPayload,
    ContinueWatchingRecord,
    UpdatePreferencesPayload,
    WatchedHistoryItem,
    WatchedMutationRequest,
    MetaSliceQueryItem,
    MetaRatingsResponse,
    AddonType,
    CatalogResponse,
    InstalledAddonsResponse,
    AddonActionResponse,
    AddonHealthResponse,
    AddonApiKeyVerifyResponse,
    AddonUpdateInfo,
    AddonUpdatesCheckResponse,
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

        release: (profileId: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('profiles_release', {
                profile_id: profileId,
            }),
    },

    // ── Preferences (/api/v1/profile/preferences) ───────────────────────────
    preferences: {
        get: async (): Promise<ProfilePreferences> => {
            const res = await callPlugin<PreferencesResponse>('preferences_get');
            return res.preferences;
        },

        update: async (payload: UpdatePreferencesPayload): Promise<ProfilePreferences> => {
            const res = await callPlugin<PreferencesResponse>('preferences_update', { payload });
            return res.preferences;
        },
    },

    // ── Device-Local Engine Settings (/api/v1/engine/settings) ──────────────
    engineSettings: {
        get: async (): Promise<EngineSettings> => {
            const res = await callPlugin<EngineSettingsResponse>('engine_settings_get');
            return res.settings;
        },

        update: async (payload: UpdateEngineSettingsPayload): Promise<EngineSettings> => {
            const res = await callPlugin<EngineSettingsResponse>('engine_settings_update', { payload });
            return res.settings;
        },

        clearCache: async (): Promise<{ deleted: number; freed: number }> => {
            return await callPlugin<{ ok: boolean; deleted: number; freed: number }>('engine_cache_clear');
        },
    },

    // ── Live Torrent Telemetry (/api/v1/ws) ─────────────────────────────────
    torrent: {
        subscribeStats: async (
            infoHash: string,
            onStats: (stats: TorrentStats) => void
        ): Promise<() => void> => {
            const channel = new Channel<TorrentStats>();
            channel.onmessage = (stats) => {
                onStats(stats);
            };
            await callPlugin<void>('torrent_stats_subscribe', {
                info_hash: infoHash,
                on_event: channel,
            });
            return () => {
                void callPlugin<void>('torrent_stats_unsubscribe');
            };
        },

        unsubscribeStats: (): Promise<void> => callPlugin<void>('torrent_stats_unsubscribe'),
    },

    // ── Playback & Streams (/api/v1/streams, /api/v1/continue-watching) ─────
    playback: {
        resolveStreams: (
            mediaType: 'movie' | 'tv' | string,
            id: string | number,
            season?: number,
            episode?: number,
            onStream?: (stream: StreamItem) => void
        ): Promise<StreamResolutionResponse> => {
            const channel = new Channel<any>((msg: any) => {
                if (msg?.event === 'stream' && msg?.data && onStream) {
                    onStream(msg.data as StreamItem);
                }
            });

            return callPlugin<StreamResolutionResponse>('streams_resolve', {
                media_type: mediaType,
                id: String(id),
                season,
                episode,
                on_event: channel,
            });
        },

        resolveSubtitles: (
            mediaType: 'movie' | 'tv' | string,
            id: string | number,
            season?: number,
            episode?: number,
            onSubtitle?: (sub: SubtitleItem) => void
        ): Promise<SubtitleResolutionResponse> => {
            const channel = new Channel<any>((msg: any) => {
                if (msg?.event === 'subtitle' && msg?.data && onSubtitle) {
                    onSubtitle(msg.data as SubtitleItem);
                }
            });

            return callPlugin<SubtitleResolutionResponse>('subtitles_resolve', {
                media_type: mediaType,
                id: String(id),
                season,
                episode,
                on_event: channel,
            });
        },

        getContinueWatching: async (): Promise<ContinueWatchingRecord[]> => {
            const res = await callPlugin<any>('continue_watching_get');
            if (Array.isArray(res)) return res;
            if (res && Array.isArray(res.items)) return res.items;
            return [];
        },

        getContinueWatchingItem: async (
            mediaType: 'movie' | 'tv' | string,
            tmdbId: string | number,
            season?: number,
            episode?: number
        ): Promise<ContinueWatchingRecord | null> => {
            const res = await callPlugin<any>('continue_watching_get_item', {
                media_type: mediaType,
                tmdb_id: String(tmdbId),
                season,
                episode,
            });
            if (!res) return null;
            if (res.item) return res.item;
            return res;
        },

        saveContinueWatching: (payload: ContinueWatchingPayload): Promise<void> =>
            callPlugin<void>('continue_watching_save', { payload }),

        deleteContinueWatching: (
            mediaType: 'movie' | 'tv' | string,
            tmdbId: string | number,
            season?: number,
            episode?: number
        ): Promise<void> =>
            callPlugin<void>('continue_watching_delete', {
                media_type: mediaType,
                tmdb_id: String(tmdbId),
                season,
                episode,
            }),
    },

    // ── Library (/api/v1/watchlist, /api/v1/favorites, /api/v1/watched) ─────
    library: {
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

        getAllCards: (limit?: number, offset?: number): Promise<{ watchlist: MediaCard[]; favorites: MediaCard[]; watched: MediaCard[] }> =>
            callPlugin<{ watchlist: MediaCard[]; favorites: MediaCard[]; watched: MediaCard[] }>('library_get_all_cards', { limit, offset }),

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

        dismissUpNext: (mediaType: 'movie' | 'tv' | string, tmdbId: number | string): Promise<{ ok: boolean; dismissed?: boolean }> =>
            callPlugin<{ ok: boolean; dismissed?: boolean }>('watched_dismiss_up_next', {
                media_type: mediaType,
                tmdb_id: String(tmdbId),
            }),
    },

    // ── Catalog (/api/v1/catalog) ───────────────────────────────────────────
    catalog: {
        get: (params?: { addonType?: AddonType; q?: string; limit?: number; offset?: number } | AddonType): Promise<CatalogResponse> => {
            const p = typeof params === 'string' ? { addonType: params } : (params ?? {});
            return callPlugin<CatalogResponse>('catalog_get', {
                addon_type: p.addonType,
                q: p.q,
                limit: p.limit,
                offset: p.offset,
            });
        },

        refresh: (): Promise<{ ok: boolean; message: string }> =>
            callPlugin<{ ok: boolean; message: string }>('catalog_refresh'),

        sources: (): Promise<{ ok: boolean; sources: string[] }> =>
            callPlugin<{ ok: boolean; sources: string[] }>('catalog_sources_list'),

        addSource: (url: string): Promise<{ ok: boolean; sources: string[] }> =>
            callPlugin<{ ok: boolean; sources: string[] }>('catalog_source_add', { url }),

        removeSource: (url: string): Promise<{ ok: boolean; sources: string[] }> =>
            callPlugin<{ ok: boolean; sources: string[] }>('catalog_source_remove', { url }),
    },

    // ── Addons (/api/v1/addons) ─────────────────────────────────────────────
    addons: {
        listInstalled: (params?: { addonType?: AddonType; q?: string; limit?: number; offset?: number } | AddonType): Promise<InstalledAddonsResponse> => {
            const p = typeof params === 'string' ? { addonType: params } : (params ?? {});
            return callPlugin<InstalledAddonsResponse>('addons_list', {
                addon_type: p.addonType,
                q: p.q,
                limit: p.limit,
                offset: p.offset,
            });
        },

        install: (addonType: AddonType, addonId: string): Promise<AddonActionResponse> =>
            callPlugin<AddonActionResponse>('addons_install', { addon_type: addonType, addon_id: addonId }),

        customInstall: (manifestUrl: string, force = false): Promise<AddonActionResponse> =>
            callPlugin<AddonActionResponse>('addons_custom_install', { manifest_url: manifestUrl, force }),

        updateStateByUid: (uid: string, isEnabled: boolean): Promise<AddonActionResponse> =>
            callPlugin<AddonActionResponse>('addons_update_state_by_uid', { uid, is_enabled: isEnabled }),

        uninstallByUid: (uid: string): Promise<{ ok: boolean; deleted?: boolean }> =>
            callPlugin<{ ok: boolean; deleted?: boolean }>('addons_uninstall_by_uid', { uid }),

        getHealthByUid: (uid: string): Promise<AddonHealthResponse> =>
            callPlugin<AddonHealthResponse>('addons_get_health_by_uid', { uid }),

        setApiKeyByUid: (uid: string, apiKey: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('addons_set_api_key_by_uid', { uid, api_key: apiKey }),

        deleteApiKeyByUid: (uid: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('addons_delete_api_key_by_uid', { uid }),

        verifyApiKeyByUid: (uid: string, apiKey: string): Promise<AddonApiKeyVerifyResponse> =>
            callPlugin<AddonApiKeyVerifyResponse>('addons_verify_api_key_by_uid', { uid, api_key: apiKey }),

        checkUpdates: (): Promise<AddonUpdatesCheckResponse> =>
            callPlugin<AddonUpdatesCheckResponse>('addons_check_updates'),

        checkUpdateByUid: (uid: string): Promise<{ ok: boolean } & AddonUpdateInfo> =>
            callPlugin<{ ok: boolean } & AddonUpdateInfo>('addons_check_update_by_uid', { uid }),

        updateByUid: (uid: string): Promise<AddonActionResponse> =>
            callPlugin<AddonActionResponse>('addons_update_by_uid', { uid }),

        updateState: (addonType: AddonType, addonId: string, isEnabled: boolean): Promise<AddonActionResponse> =>
            callPlugin<AddonActionResponse>('addons_update_state', { addon_type: addonType, addon_id: addonId, is_enabled: isEnabled }),

        uninstall: (addonType: AddonType, addonId: string): Promise<{ ok: boolean; deleted: boolean }> =>
            callPlugin<{ ok: boolean; deleted: boolean }>('addons_uninstall', { addon_type: addonType, addon_id: addonId }),

        getHealth: (addonType: AddonType, addonId: string): Promise<AddonHealthResponse> =>
            callPlugin<AddonHealthResponse>('addons_get_health', { addon_type: addonType, addon_id: addonId }),

        setApiKey: (addonType: AddonType, addonId: string, apiKey: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('addons_set_api_key', { addon_type: addonType, addon_id: addonId, api_key: apiKey }),

        deleteApiKey: (addonType: AddonType, addonId: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('addons_delete_api_key', { addon_type: addonType, addon_id: addonId }),

        verifyApiKey: (addonType: AddonType, addonId: string, apiKey: string): Promise<AddonApiKeyVerifyResponse> =>
            callPlugin<AddonApiKeyVerifyResponse>('addons_verify_api_key', { addon_type: addonType, addon_id: addonId, api_key: apiKey }),
    },

    // ── Meta Slices (/api/v1/meta/ratings) ──────────────────────────────────
    meta: {
        getRatings: (items: MetaSliceQueryItem[]): Promise<MetaRatingsResponse> =>
            callPlugin<MetaRatingsResponse>('meta_get_ratings', { items }),
    },

    // ── YouTube Trailer Resolution (/api/v1/trailer/resolve) ────────────────
    trailer: {
        resolve: (videoIds: string[]): Promise<{ results: Array<{ video_id: string; url: string | null; is_hls: boolean; source: string | null }> }> =>
            callPlugin('trailer_resolve', { video_ids: videoIds }),
    },

    // ── Component Versions (Core live health + Shell compile-time version) ───
    getComponentVersions: (): Promise<{ coreVersion: string | null; shellVersion: string }> =>
        callPlugin('get_component_versions'),
};
