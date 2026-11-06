// ============================================================================
// Delulu Shell Lib - Central IPC Client
// Robust, typesafe IPC communication between Tauri Webview and Rust Shell Plugin
// ============================================================================

import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn as TauriUnlistenFn } from '@tauri-apps/api/event';

export type UnlistenFn = TauriUnlistenFn;

export const PLUGIN_PREFIX = 'delulu-shell';

/**
 * Check whether the execution environment has Tauri IPC bindings available.
 */
export function isTauriAvailable(): boolean {
    return (
        typeof window !== 'undefined' &&
        ('__TAURI_INTERNALS__' in window || '__TAURI__' in window)
    );
}

/**
 * Invoke a command with automatic direct and plugin namespace resolution.
 */
export async function callPlugin<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
    // Normalize args so both camelCase and snake_case keys are present!
    // This strictly prevents "missing field profileId" / "missing field profile_id" mismatch errors across Tauri IPC.
    const normalizedArgs: Record<string, unknown> = { ...args };
    for (const [key, value] of Object.entries(args)) {
        if (value !== undefined) {
            // snake_case -> camelCase (e.g. profile_id -> profileId)
            const camelKey = key.replace(/_([a-z0-9])/g, (_, g) => g.toUpperCase());
            if (!(camelKey in normalizedArgs)) {
                normalizedArgs[camelKey] = value;
            }
            // camelCase -> snake_case (e.g. profileId -> profile_id)
            const snakeKey = key.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`);
            if (!(snakeKey in normalizedArgs)) {
                normalizedArgs[snakeKey] = value;
            }
        }
    }

    try {
        // 1. Direct App Command invocation (Fastest, zero capability ACL overhead)
        return await invoke<T>(cmd, normalizedArgs);
    } catch (err) {
        // 2. If direct command is not found, attempt namespaced plugin call
        const errStr = typeof err === 'string' ? err : (err instanceof Error ? err.message : String(err));
        if (errStr.includes('not found') && !cmd.startsWith('plugin:')) {
            try {
                return await invoke<T>(`plugin:${PLUGIN_PREFIX}|${cmd}`, normalizedArgs);
            } catch {
                throw err instanceof Error ? err : new Error(errStr);
            }
        }
        throw err instanceof Error ? err : new Error(errStr);
    }
}

/**
 * Listen for a typed global or plugin event with clean cleanup handler.
 */
export async function listenEvent<T>(
    eventName: string,
    handler: (payload: T) => void
): Promise<UnlistenFn> {
    return listen<T>(eventName, (event: { payload: T }) => {
        handler(event.payload);
    });
}
