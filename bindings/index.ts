// ============================================================================
// Delulu Shell Lib - Client Bindings
// Unified exports for Core Bridge, Layout Engine & OS Deep-Linking
// ============================================================================

export * from './types';
export * from './ipc';
export * from './core';
export * from './engine';
export * from './deeplink';
export * from './player';
export * from './window';

import { coreApi } from './core';
import { engineApi } from './engine';
import { deeplinkApi } from './deeplink';
import { playerApi } from './player';
import { windowApi } from './window';

export const delulu = {
    core: coreApi,
    engine: engineApi,
    deeplink: deeplinkApi,
    player: playerApi,
    window: windowApi,
};

export default delulu;
