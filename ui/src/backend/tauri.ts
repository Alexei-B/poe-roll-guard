import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import type { Backend } from './index';
import type { Config, Snapshot } from './types';

/** The backend inside the application: commands and events of the Rust process. */
export const tauriBackend: Backend = {
  getModDb: () => invoke('get_mod_db'),
  getConfig: () => invoke('get_config'),
  saveConfig: (config) => invoke('save_config', { config }),
  getSnapshot: () => invoke('get_snapshot'),
  validateProfiles: (profiles) => invoke('validate_profiles', { profiles }),
  evaluateItem: (text, profile) => invoke('evaluate_item', { text, profile }),
  setArmed: (armed) => invoke('set_armed', { armed }),
  beginHotkeyCapture: (action) => invoke('begin_hotkey_capture', { action }),
  cancelHotkeyCapture: () => invoke('cancel_hotkey_capture'),
  onSnapshot: (listener) =>
    listen<Snapshot>('snapshot', (event) => {
      listener(event.payload);
    }),
  onConfig: (listener) =>
    listen<Config>('config', (event) => {
      listener(event.payload);
    }),
};
