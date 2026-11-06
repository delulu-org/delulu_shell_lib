// ============================================================================
// Delulu Shell Lib - Client Bindings
// Unified exports for Core Bridge, Layout Engine & OS Deep-Linking
// ============================================================================

export * from './types';
export * from './ipc';
export * from './core';
export * from './engine';
export * from './deeplink';

import { coreApi } from './core';
import { engineApi } from './engine';
import { deeplinkApi } from './deeplink';

export const delulu = {
    core: coreApi,
    engine: engineApi,
    deeplink: deeplinkApi,
};

export default delulu;
