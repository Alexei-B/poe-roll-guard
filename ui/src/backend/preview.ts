import modDb from '../../../data/mod-db.json';

import { SAMPLE_ADVICE, SAMPLE_CONFIG, SCENES, sampleSnapshot } from './fixtures';
import type { Scene } from './fixtures';
import type { Backend, Unsubscribe } from './index';
import type { Config, ModDb, Snapshot } from './types';

/**
 * A stand-in for the Rust backend, for working on the interface in a plain
 * browser. It keeps a configuration in memory and shows a fixed scene, chosen
 * with `?scene=` in the address. It judges nothing: validation finds no
 * problems and every pasted item gets the same sample verdict.
 */
export function createPreviewBackend(parameters: URLSearchParams): Backend {
  let config: Config = structuredClone(SAMPLE_CONFIG);
  let snapshot: Snapshot = sampleSnapshot(sceneNamed(parameters.get('scene')));
  const snapshotListeners = new Set<(snapshot: Snapshot) => void>();
  const configListeners = new Set<(config: Config) => void>();

  const publish = (change: Partial<Snapshot>) => {
    snapshot = { ...snapshot, ...change };

    for (const listener of snapshotListeners) {
      listener(snapshot);
    }
  };

  return {
    getModDb: () => Promise.resolve(modDb as ModDb),
    getConfig: () => Promise.resolve(config),
    saveConfig: (next) => {
      config = structuredClone(next);

      for (const listener of configListeners) {
        listener(config);
      }

      return Promise.resolve(config);
    },
    getSnapshot: () => Promise.resolve(snapshot),
    validateProfiles: (profiles) => Promise.resolve(profiles.map(() => [])),
    evaluateItem: (text) =>
      text.includes('Item Class:')
        ? Promise.resolve(structuredClone(SAMPLE_ADVICE.augment))
        : Promise.reject(new Error('This does not look like an item copied from the game.')),
    setArmed: (armed) => {
      publish({ armed });
      return Promise.resolve();
    },
    beginHotkeyCapture: (action) => {
      publish({ capturing: action });
      return Promise.resolve();
    },
    cancelHotkeyCapture: () => {
      publish({ capturing: null });
      return Promise.resolve();
    },
    onSnapshot: (listener) => Promise.resolve(listen(snapshotListeners, listener)),
    onConfig: (listener) => Promise.resolve(listen(configListeners, listener)),
  };
}

function sceneNamed(name: string | null): Scene {
  return SCENES.find((scene) => scene === name) ?? 'idle';
}

function listen<T>(listeners: Set<T>, listener: T): Unsubscribe {
  listeners.add(listener);

  return () => {
    listeners.delete(listener);
  };
}
