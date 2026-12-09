/**
 * Sample data for the browser preview and for tests. Nothing here is part of
 * the application itself.
 */

import type { Advice, Config, ModReport, Profile, Snapshot } from './types';

/** The states of the running session the preview can show. */
export const SCENES = [
  'off',
  'idle',
  'checking',
  'reroll',
  'augment',
  'done',
  'unreadable',
] as const;

export type Scene = (typeof SCENES)[number];

export const SAMPLE_PROFILE: Profile = {
  id: 'starter-minion-physical',
  name: 'Minion physical jewel',
  base: 'ghastly-eye-jewel',
  rule: {
    type: 'all',
    rules: [
      { type: 'mod', family: 'MinionAddedPhysicalDamage', worstTier: 2 },
      {
        type: 'any',
        rules: [
          { type: 'mod', family: 'MinionAttackAndCastSpeed', worstTier: 1 },
          { type: 'mod', family: 'MinionLifeLeech', worstTier: 1 },
          { type: 'mod', family: 'ChanceToBlockIfDamagedRecently', worstTier: 1 },
        ],
      },
    ],
  },
};

export const SAMPLE_CONFIG: Config = {
  settings: {
    hotkeys: {
      check: { key: 'Space', ctrl: false, alt: false, shift: false },
      unlock: { key: 'Space', ctrl: true, alt: false, shift: false },
      toggle: { key: 'F7', ctrl: false, alt: false, shift: false },
    },
    requireCheck: true,
    autoRescan: true,
    rescanDelayMs: 150,
    rescanRetries: 2,
    gameWindowTitle: 'Path of Exile',
    guardRadiusPermille: 35,
    itemReachPermille: 200,
    orbRadiusPermille: 20,
    overlay: { xPercent: 50, yPercent: 3 },
  },
  profiles: [SAMPLE_PROFILE],
  activeProfile: SAMPLE_PROFILE.id,
};

const PHYSICAL: ModReport = {
  generation: 'prefix',
  name: 'Tempered',
  lines: ['Minions deal 19 to 26 additional Physical Damage'],
  family: 'MinionAddedPhysicalDamage',
  tier: 2,
  gameTierDiffers: null,
  wanted: true,
};

const SPEED: ModReport = {
  generation: 'suffix',
  name: 'of Training',
  lines: ['Minions have 5% increased Attack Speed', 'Minions have 5% increased Cast Speed'],
  family: 'MinionAttackAndCastSpeed',
  tier: 1,
  gameTierDiffers: null,
  wanted: true,
};

const JUNK: ModReport = {
  generation: 'suffix',
  name: 'of Rejuvenation',
  lines: ['Regenerate 5.2 Life per second'],
  family: 'LifeRegeneration',
  tier: 4,
  gameTierDiffers: null,
  wanted: false,
};

const CONDITIONS = [
  {
    family: 'MinionAddedPhysicalDamage',
    label: 'Minions deal # to # additional Physical Damage',
    worstTier: 2,
    needsItemLevel: null,
  },
  {
    family: 'MinionAttackAndCastSpeed',
    label: 'Minions have #% increased Attack Speed / Minions have #% increased Cast Speed',
    worstTier: 1,
    needsItemLevel: null,
  },
  {
    family: 'MinionLifeLeech',
    label: 'Minions Leech #% of Damage as Life',
    worstTier: 1,
    needsItemLevel: null,
  },
  {
    family: 'ChanceToBlockIfDamagedRecently',
    label: '+#% Chance to Block Attack Damage if you were Damaged by a Hit Recently',
    worstTier: 1,
    needsItemLevel: null,
  },
] as const;

/** An item judged the way each verdict is reached. */
export const SAMPLE_ADVICE: Record<
  'done' | 'augment' | 'reroll' | 'unreadable' | 'outOfReach',
  Advice
> = {
  done: {
    verdict: 'done',
    obstacle: null,
    matchLevel: 'full',
    itemName: 'Tempered Ghastly Eye Jewel of Training',
    itemLevel: 84,
    outOfReach: false,
    mods: [PHYSICAL, SPEED],
    conditions: [
      { ...CONDITIONS[0], met: true, heldTier: 2 },
      { ...CONDITIONS[1], met: true, heldTier: 1 },
      { ...CONDITIONS[2], met: false, heldTier: null },
      { ...CONDITIONS[3], met: false, heldTier: null },
    ],
    completions: [],
  },
  augment: {
    verdict: 'augment',
    obstacle: null,
    matchLevel: 'partial',
    itemName: 'Tempered Ghastly Eye Jewel',
    itemLevel: 84,
    outOfReach: false,
    mods: [PHYSICAL],
    conditions: [
      { ...CONDITIONS[0], met: true, heldTier: 2 },
      { ...CONDITIONS[1], met: false, heldTier: null },
      { ...CONDITIONS[2], met: false, heldTier: null },
      { ...CONDITIONS[3], met: false, heldTier: null },
    ],
    completions: [CONDITIONS[1].label, CONDITIONS[2].label, CONDITIONS[3].label],
  },
  reroll: {
    verdict: 'reroll',
    obstacle: null,
    matchLevel: 'partial',
    itemName: 'Tempered Ghastly Eye Jewel of Rejuvenation',
    itemLevel: 84,
    outOfReach: false,
    mods: [PHYSICAL, JUNK],
    conditions: [
      { ...CONDITIONS[0], met: true, heldTier: 2 },
      { ...CONDITIONS[1], met: false, heldTier: null },
      { ...CONDITIONS[2], met: false, heldTier: null },
      { ...CONDITIONS[3], met: false, heldTier: null },
    ],
    completions: [],
  },
  outOfReach: {
    verdict: 'reroll',
    obstacle: null,
    matchLevel: 'partial',
    itemName: 'Ghastly Eye Jewel of Training',
    itemLevel: 68,
    outOfReach: true,
    mods: [SPEED],
    conditions: [
      { ...CONDITIONS[0], met: false, heldTier: null, needsItemLevel: 72 },
      { ...CONDITIONS[1], met: true, heldTier: 1 },
      { ...CONDITIONS[2], met: false, heldTier: null },
      { ...CONDITIONS[3], met: false, heldTier: null },
    ],
    completions: [],
  },
  unreadable: {
    verdict: 'unreadable',
    obstacle: 'unknownModifier',
    matchLevel: 'none',
    itemName: 'Ghastly Eye Jewel of Mystery',
    itemLevel: 84,
    outOfReach: false,
    mods: [
      {
        generation: 'suffix',
        name: 'of Mystery',
        lines: ['A modifier added to the game after this database was built'],
        family: null,
        tier: null,
        gameTierDiffers: null,
        wanted: false,
      },
    ],
    conditions: [],
    completions: [],
  },
};

const IDLE: Snapshot = {
  armed: true,
  gameFocused: true,
  lock: null,
  hand: { state: 'empty' },
  blocked: false,
  finishedItems: 0,
  advice: null,
  notice: null,
  blockedClicks: 0,
  checking: false,
  profileName: SAMPLE_PROFILE.name,
  profileUsable: true,
  capturing: null,
  hotkeys: { check: 'Space', unlock: 'Ctrl+Space', toggle: 'F7' },
};

/** The session as it looks in each scene. */
export function sampleSnapshot(scene: Scene): Snapshot {
  const advice = structuredClone(SAMPLE_ADVICE);

  switch (scene) {
    case 'off':
      return { ...IDLE, armed: false };
    case 'idle':
      return IDLE;
    case 'checking':
      return { ...IDLE, checking: true };
    case 'reroll':
      return {
        ...IDLE,
        lock: 'open',
        hand: { state: 'holding', orb: 'alteration' },
        advice: advice.reroll,
      };
    case 'augment':
      return { ...IDLE, lock: 'useAugment', blocked: true, advice: advice.augment };
    case 'done':
      return {
        ...IDLE,
        lock: 'done',
        blocked: true,
        finishedItems: 1,
        advice: advice.done,
        blockedClicks: 3,
      };
    case 'unreadable':
      return { ...IDLE, lock: 'unreadable', blocked: true, advice: advice.unreadable };
  }
}
