import { invoke } from '@tauri-apps/api/core';
import { type HealthResponse, HEALTH_CHECK_COMMAND } from './generated';

/** The only desktop access point for the React shell. Not an HTTP/FS proxy. */
export const desktopClient = {
  healthCheck(): Promise<HealthResponse> {
    return invoke<HealthResponse>(HEALTH_CHECK_COMMAND);
  },
};
