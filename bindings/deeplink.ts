import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { DeepLinkPayload } from './types';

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

export const deeplinkApi = {
    parse: (url: string): Promise<DeepLinkPayload> =>
        callPlugin<DeepLinkPayload>('parse_deep_link', { url }),

    trigger: (url: string): Promise<void> =>
        callPlugin<void>('trigger_deep_link', { url }),

    onAuthCallback: (handler: (payload: DeepLinkPayload) => void): Promise<UnlistenFn> => {
        return listen<DeepLinkPayload>('delulu://auth/callback', (event) => {
            handler(event.payload);
        });
    },
};
