import { invoke } from '@tauri-apps/api/core';
import type {
    Account,
    AccountResponse,
    CoreSession,
    DeviceIdentity,
    InstalledAddon,
    OAuthUrlResponse,
    ProfileListResponse,
    ProfileSingleResponse,
    StreamResolutionResponse,
    ContinueWatchingPayload,
} from './types';

async function callPlugin<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
    try {
        return await invoke<T>(`plugin:delulu_shell|${cmd}`, args);
    } catch (err) {
        if (typeof err === 'string' && (err.includes('not found') || err.includes('plugin:delulu_shell'))) {
            return await invoke<T>(cmd, args);
        }
        throw err;
    }
}

export const coreApi = {
    session: {
        get: (): Promise<CoreSession> => callPlugin<CoreSession>('get_core_session'),
    },

    device: {
        getIdentity: (): Promise<DeviceIdentity> => callPlugin<DeviceIdentity>('core_get_device_identity'),
        updateLabel: (label: string): Promise<DeviceIdentity> =>
            callPlugin<DeviceIdentity>('core_update_device_label', { label }),
    },

    auth: {
        getAccount: (): Promise<AccountResponse> => callPlugin<AccountResponse>('core_get_account'),

        createLocalAccount: (displayName?: string): Promise<AccountResponse> =>
            callPlugin<AccountResponse>('core_create_local_account', { displayName }),

        cloudSignup: (email: string, password: string): Promise<AccountResponse> =>
            callPlugin<AccountResponse>('core_cloud_signup', { email, password }),

        cloudLogin: (email: string, password: string): Promise<AccountResponse> =>
            callPlugin<AccountResponse>('core_cloud_login', { email, password }),

        cloudOAuthUrl: (provider: 'github' | 'discord' | string): Promise<OAuthUrlResponse> =>
            callPlugin<OAuthUrlResponse>('core_cloud_oauth_url', { provider }),

        cloudCallback: (params: { url?: string; code?: string; state?: string }): Promise<AccountResponse> =>
            callPlugin<AccountResponse>('core_cloud_callback', {
                url: params.url,
                code: params.code,
                state: params.state,
            }),

        switchAccount: (accountId: string): Promise<AccountResponse> =>
            callPlugin<AccountResponse>('core_switch_account', { accountId }),

        listAccounts: (): Promise<{ ok: boolean; accounts: Account[] }> =>
            callPlugin<{ ok: boolean; accounts: Account[] }>('core_list_accounts'),

        deleteAccount: (): Promise<void> => callPlugin<void>('core_delete_account'),

        logout: (): Promise<void> => callPlugin<void>('core_logout_account'),
    },

    profiles: {
        list: (): Promise<ProfileListResponse> => callPlugin<ProfileListResponse>('core_list_profiles'),

        create: (name: string, avatarSeed?: string, pin?: string): Promise<ProfileSingleResponse> =>
            callPlugin<ProfileSingleResponse>('core_create_profile', { name, avatarSeed, pin }),

        setupLocalOnboarding: (name: string, avatarSeed?: string, pin?: string): Promise<ProfileSingleResponse> =>
            callPlugin<ProfileSingleResponse>('core_setup_local_onboarding', { name, avatarSeed, pin }),

        select: (profileId: string, pin?: string): Promise<ProfileSingleResponse> =>
            callPlugin<ProfileSingleResponse>('core_select_profile', { profileId, pin }),

        update: (profileId: string, name?: string, avatarSeed?: string): Promise<ProfileSingleResponse> =>
            callPlugin<ProfileSingleResponse>('core_update_profile', {
                profileId,
                name,
                avatarSeed,
            }),

        delete: (profileId: string, pin?: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('core_delete_profile', { profileId, pin }),

        setPin: (profileId: string, pin?: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('core_set_pin', { profileId, pin }),

        heartbeat: (profileId: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('core_heartbeat_profile', { profileId }),

        release: (profileId: string): Promise<{ ok: boolean }> =>
            callPlugin<{ ok: boolean }>('core_release_profile', { profileId }),
    },

    playback: {
        resolveStreams: (mediaType: 'movie' | 'tv' | string, id: string): Promise<StreamResolutionResponse> =>
            callPlugin<StreamResolutionResponse>('core_resolve_streams', { mediaType, id }),

        getContinueWatching: (): Promise<ContinueWatchingPayload[]> =>
            callPlugin<ContinueWatchingPayload[]>('core_get_continue_watching'),

        saveContinueWatching: (payload: ContinueWatchingPayload): Promise<void> =>
            callPlugin<void>('core_save_continue_watching', { payload }),
    },

    addons: {
        listInstalled: (): Promise<{ ok: boolean; addons: InstalledAddon[] }> =>
            callPlugin<{ ok: boolean; addons: InstalledAddon[] }>('core_list_installed_addons'),

        install: (manifestUrl: string): Promise<{ ok: boolean; addon: InstalledAddon }> =>
            callPlugin<{ ok: boolean; addon: InstalledAddon }>('core_install_addon', { manifestUrl }),
    },
};
