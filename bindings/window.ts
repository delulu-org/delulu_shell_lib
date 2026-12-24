// ============================================================================
// Delulu Shell Lib - Window Client Bindings
// Native OS window fullscreen & corner preferences
// ============================================================================

import { callPlugin, listenEvent, type UnlistenFn } from './ipc';

export const windowApi = {
    /** Toggle native borderless fullscreen without webview reflow flicker */
    toggleFullscreen: (): Promise<boolean> => callPlugin<boolean>('app_toggle_fullscreen'),

    /** Query native fullscreen state */
    isFullscreen: (): Promise<boolean> => callPlugin<boolean>('app_is_fullscreen'),

    /** Listen to native window fullscreen changes */
    onFullscreenChanged: (callback: (isFullscreen: boolean) => void): Promise<UnlistenFn> =>
        listenEvent<boolean>('window-fullscreen-changed', callback),
};
