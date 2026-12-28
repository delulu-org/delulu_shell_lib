// ============================================================================
// Delulu Shell Lib - Central IPC Client
// Platform-neutral IPC client (Tauri on desktop, JNI NativeModule on mobile)
// ============================================================================

export type UnlistenFn = () => void;

export interface ShellTransport {
    invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
    listen?: <T>(eventName: string, handler: (payload: T) => void) => Promise<UnlistenFn>;
    createChannel?: <T>(onMessage?: (message: T) => void) => unknown;
}

let registeredTransport: ShellTransport | null = null;

/**
 * Register the platform IPC transport (Tauri on desktop, DeluluShell NativeModule on mobile).
 */
export function registerShellTransport(transport: ShellTransport): void {
    registeredTransport = transport;
}

export class Channel<T = unknown> {
    readonly raw: unknown;
    private _onmessage: ((message: T) => void) | null = null;

    constructor(onmessage?: (message: T) => void) {
        this._onmessage = onmessage ?? null;
        if (registeredTransport?.createChannel) {
            this.raw = registeredTransport.createChannel<T>((msg) => {
                this._onmessage?.(msg);
            });
        }
    }

    set onmessage(handler: ((message: T) => void) | null) {
        this._onmessage = handler;
    }

    get onmessage(): ((message: T) => void) | null {
        return this._onmessage;
    }

    toJSON(): unknown {
        return this.raw ?? null;
    }
}

export const PLUGIN_PREFIX = 'delulu-shell';

let onProfileSessionExpiredHandler: ((reason: string) => void) | null = null;

/**
 * Register a single global handler invoked whenever any core IPC call fails
 * with `invalid_profile_session` or `no_profile_session`.
 */
export function setOnProfileSessionExpired(
    handler: ((reason: string) => void) | null
): void {
    onProfileSessionExpiredHandler = handler;
}

function maybeNotifyProfileSessionExpired(errStr: string): void {
    if (
        errStr.startsWith('invalid_profile_session:') ||
        errStr.startsWith('no_profile_session:') ||
        errStr === 'invalid_profile_session' ||
        errStr === 'no_profile_session'
    ) {
        onProfileSessionExpiredHandler?.(errStr);
    }
}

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
    const transport = registeredTransport;
    if (!transport) {
        throw new Error('Delulu shell transport is not registered. Call registerShellTransport(...) at startup.');
    }

    // Normalize args so both camelCase and snake_case keys are present!
    // This strictly prevents "missing field profileId" / "missing field profile_id" mismatch errors across IPC.
    const normalizedArgs: Record<string, unknown> = {};
    for (const [key, rawValue] of Object.entries(args)) {
        const value = rawValue instanceof Channel && rawValue.raw ? rawValue.raw : rawValue;
        normalizedArgs[key] = value;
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
        return await transport.invoke<T>(cmd, normalizedArgs);
    } catch (err) {
        // 2. If direct command is not found, attempt namespaced plugin call
        const errStr = typeof err === 'string' ? err : (err instanceof Error ? err.message : String(err));
        if (errStr.includes('not found') && !cmd.startsWith('plugin:')) {
            try {
                return await transport.invoke<T>(`plugin:${PLUGIN_PREFIX}|${cmd}`, normalizedArgs);
            } catch (fallbackErr) {
                const fallbackStr =
                    typeof fallbackErr === 'string'
                        ? fallbackErr
                        : fallbackErr instanceof Error
                          ? fallbackErr.message
                          : String(fallbackErr);
                maybeNotifyProfileSessionExpired(fallbackStr);
                throw fallbackErr instanceof Error ? fallbackErr : new Error(fallbackStr);
            }
        }
        maybeNotifyProfileSessionExpired(errStr);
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
    if (!registeredTransport?.listen) {
        return () => {};
    }
    return registeredTransport.listen<T>(eventName, handler);
}

