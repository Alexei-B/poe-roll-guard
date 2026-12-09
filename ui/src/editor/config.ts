/** Pure edits to a configuration. Each returns a new configuration. */

import type { Config, Profile } from '../backend/types';

/** A profile for `base` with nothing in its rule yet. */
export function emptyProfile(id: string, base: string): Profile {
  return { id, name: 'New profile', base, rule: { type: 'all', rules: [] } };
}

/** Adds a profile. The first profile of a configuration becomes the one in use. */
export function addProfile(config: Config, profile: Profile): Config {
  return {
    ...config,
    profiles: [...config.profiles, profile],
    activeProfile: config.activeProfile ?? profile.id,
  };
}

/** Replaces the profile that has the same identifier as `profile`. */
export function replaceProfile(config: Config, profile: Profile): Config {
  const profiles = config.profiles.map((existing) =>
    existing.id === profile.id ? profile : existing,
  );

  return { ...config, profiles };
}

/**
 * Removes a profile. If it was the one in use, the first remaining profile
 * takes over.
 */
export function removeProfile(config: Config, id: string): Config {
  const profiles = config.profiles.filter((profile) => profile.id !== id);
  const activeProfile =
    config.activeProfile === id ? (profiles[0]?.id ?? null) : config.activeProfile;

  return { ...config, profiles, activeProfile };
}

/** Whether two configurations hold the same data. */
export function sameConfig(a: Config, b: Config): boolean {
  return a === b || JSON.stringify(a) === JSON.stringify(b);
}
