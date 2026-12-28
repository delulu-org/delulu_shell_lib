// ============================================================================
// Delulu Shell Lib - Deep Link API Client
// Protocol scheme registration, URI parsing, and OS callback dispatching
// ============================================================================

import { callPlugin, listenEvent, type UnlistenFn } from './ipc';
import type {
    DeepLinkAddonInstallEventPayload,
    DeepLinkAuthEventPayload,
    DeepLinkPayload,
} from './types';

export const DEEP_LINK_AUTH_EVENT = 'delulu://auth/callback';
export const DEEP_LINK_ADDON_INSTALL_EVENT = 'delulu://addon/install';

export const deeplinkApi = {
    /**
     * Parse any delulu:// URL into a typed tagged structure.
     */
    parse: (url: string): Promise<DeepLinkPayload> =>
        callPlugin<DeepLinkPayload>('parse_deep_link', { url }),

    /**
     * Programmatically trigger handling of an incoming deep link URL.
     */
    trigger: (url: string): Promise<void> =>
        callPlugin<void>('trigger_deep_link', { url }),

    /**
     * Subscribe to incoming authentication callback events from OAuth or external redirects.
     */
    onAuthCallback: (handler: (payload: DeepLinkAuthEventPayload) => void): Promise<UnlistenFn> => {
        return listenEvent<DeepLinkAuthEventPayload>(DEEP_LINK_AUTH_EVENT, (payload) => {
            handler(payload);
        });
    },

    /**
     * Drain the oldest buffered authentication callback, if any.
     *
     * Auth callbacks arriving while no page is listening (cold start, app
     * reload) are buffered in Rust and must be consumed here or they expire
     * after 10 minutes. Call this once on app boot, before/alongside the
     * `onAuthCallback` listener registration.
     */
    takePendingAuthCallback: (): Promise<DeepLinkAuthEventPayload | null> =>
        callPlugin<DeepLinkAuthEventPayload | null>('take_pending_auth_callback'),

    onAddonInstall: (handler: (payload: DeepLinkAddonInstallEventPayload) => void): Promise<UnlistenFn> => {
        return listenEvent<DeepLinkAddonInstallEventPayload>(DEEP_LINK_ADDON_INSTALL_EVENT, (payload) => {
            handler(payload);
        });
    },

    takePendingAddonInstall: (): Promise<DeepLinkAddonInstallEventPayload | null> =>
        callPlugin<DeepLinkAddonInstallEventPayload | null>('take_pending_addon_install'),
};
