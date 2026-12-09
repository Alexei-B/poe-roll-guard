import { SAMPLE_CONFIG, SAMPLE_PROFILE } from '../backend/fixtures';

import { addProfile, emptyProfile, removeProfile, replaceProfile, sameConfig } from './config';

const second = emptyProfile('second', 'hypnotic-eye-jewel');

describe('addProfile', () => {
  it('keeps the profile in use', () => {
    const config = addProfile(SAMPLE_CONFIG, second);

    expect(config.profiles.map((profile) => profile.id)).toEqual([SAMPLE_PROFILE.id, 'second']);
    expect(config.activeProfile).toBe(SAMPLE_PROFILE.id);
  });

  it('puts the first profile of a configuration in use', () => {
    const empty = { ...SAMPLE_CONFIG, profiles: [], activeProfile: null };

    expect(addProfile(empty, second).activeProfile).toBe('second');
  });
});

describe('replaceProfile', () => {
  it('swaps the profile with the same identifier', () => {
    const renamed = { ...SAMPLE_PROFILE, name: 'Renamed' };
    const config = replaceProfile(addProfile(SAMPLE_CONFIG, second), renamed);

    expect(config.profiles).toEqual([renamed, second]);
  });
});

describe('removeProfile', () => {
  const both = addProfile(SAMPLE_CONFIG, second);

  it('hands over to the first remaining profile when the one in use goes', () => {
    expect(removeProfile(both, SAMPLE_PROFILE.id)).toMatchObject({
      profiles: [second],
      activeProfile: 'second',
    });
  });

  it('leaves the profile in use alone otherwise', () => {
    expect(removeProfile(both, 'second').activeProfile).toBe(SAMPLE_PROFILE.id);
  });

  it('leaves no profile in use when none remain', () => {
    expect(removeProfile(SAMPLE_CONFIG, SAMPLE_PROFILE.id).activeProfile).toBeNull();
  });
});

describe('sameConfig', () => {
  it('compares the data, not the objects', () => {
    expect(sameConfig(SAMPLE_CONFIG, structuredClone(SAMPLE_CONFIG))).toBe(true);
    expect(sameConfig(SAMPLE_CONFIG, addProfile(SAMPLE_CONFIG, second))).toBe(false);
  });
});
