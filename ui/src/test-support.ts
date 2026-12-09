/** Helpers shared by the component tests. */

import modDb from '../../data/mod-db.json';

import type { Backend } from './backend';
import type { Scene } from './backend/fixtures';
import { createPreviewBackend } from './backend/preview';
import type { Base, ModDb } from './backend/types';

export const MOD_DB = modDb as ModDb;

/** A base item of the bundled database. */
export function baseNamed(id: string): Base {
  const base = MOD_DB.bases.find((candidate) => candidate.id === id);

  if (base === undefined) {
    throw new Error(`The database has no base item ${id}`);
  }

  return base;
}

/** An in-memory backend showing `scene`, with some of its methods replaced. */
export function fakeBackend(scene: Scene = 'idle', overrides: Partial<Backend> = {}): Backend {
  return { ...createPreviewBackend(new URLSearchParams({ scene })), ...overrides };
}
