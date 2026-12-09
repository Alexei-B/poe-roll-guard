import type { Advice, Config, HotkeyAction, ModDb, Problem, Profile, Snapshot } from './types';

/** Stops a subscription. */
export type Unsubscribe = () => void;

/** Everything the windows ask of the Rust backend. */
export interface Backend {
  getModDb(): Promise<ModDb>;
  getConfig(): Promise<Config>;
  /** Stores a configuration and resolves with it as stored. */
  saveConfig(config: Config): Promise<Config>;
  getSnapshot(): Promise<Snapshot>;
  /** Resolves with the problems of each profile, in order. */
  validateProfiles(profiles: Profile[]): Promise<Problem[][]>;
  /** Judges pasted item text. Rejects if the text is not an item. */
  evaluateItem(text: string, profile: Profile): Promise<Advice>;
  setArmed(armed: boolean): Promise<void>;
  beginHotkeyCapture(action: HotkeyAction): Promise<void>;
  cancelHotkeyCapture(): Promise<void>;
  onSnapshot(listener: (snapshot: Snapshot) => void): Promise<Unsubscribe>;
  onConfig(listener: (config: Config) => void): Promise<Unsubscribe>;
}

/**
 * Connects to the backend. Inside the application that is the Rust process;
 * in a plain browser during development it is an in-memory stand-in, so the
 * interface can be worked on without building the application.
 */
export async function connect(): Promise<Backend> {
  if ('__TAURI_INTERNALS__' in window) {
    const { tauriBackend } = await import('./tauri');
    return tauriBackend;
  }
  if (import.meta.env.DEV) {
    const { createPreviewBackend } = await import('./preview');
    return createPreviewBackend(new URLSearchParams(window.location.search));
  }
  throw new Error('Roll Guard must be opened from the application.');
}
