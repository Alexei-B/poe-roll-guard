/** The wording of everything the backend reports as a code. */

import type {
  Hand,
  HotkeyAction,
  Lock,
  MatchLevel,
  Notice,
  Obstacle,
  Problem,
  Verdict,
} from '../backend/types';

/** The hotkeys as text, as they appear in a snapshot. */
export type HotkeyNames = Readonly<Record<HotkeyAction, string>>;

const VERDICTS: Readonly<Record<Verdict, string>> = {
  done: 'Match. Stop rolling.',
  augment: 'Use an Orb of Augmentation',
  reroll: 'No match. Roll again.',
  transmute: 'Normal item. Use an Orb of Transmutation.',
  notApplicable: 'Not judged',
  unreadable: 'Could not read this item',
};

const OBSTACLES: Readonly<Record<Obstacle, string>> = {
  invalidProfile: 'The profile has problems. Fix it in the rule editor.',
  wrongBase: 'This is not the base item the profile is for.',
  unsupportedRarity: 'Only normal and magic items are judged.',
  corrupted: 'The item is corrupted and cannot be rolled.',
  mirrored: 'The item is mirrored and cannot be rolled.',
  unidentified: 'The item is unidentified.',
  unexpectedModifiers: 'Its modifiers do not look like those of a magic item.',
  unknownModifier: 'One of its modifiers is not in the modifier database.',
};

const MATCH_LEVELS: Readonly<Record<MatchLevel, string>> = {
  full: 'Full match',
  partial: 'Partial match',
  none: 'No match',
};

const ACTIONS: Readonly<Record<HotkeyAction, string>> = {
  check: 'Check the item under the cursor',
  unlock: 'Unlock the item under the cursor',
  toggle: 'Turn guarding on or off',
};

const ORBS = {
  alteration: 'Orb of Alteration',
  augmentation: 'Orb of Augmentation',
} as const;

export function verdictText(verdict: Verdict): string {
  return VERDICTS[verdict];
}

/** The headline for an item that no roll can make match the rule. */
export const OUT_OF_REACH = 'This item can never match.';

/** Why no roll can make an item of this level match the rule. */
export function outOfReachText(itemLevel: number | null): string {
  const level = itemLevel === null ? 'Its item level' : `Its item level, ${String(itemLevel)},`;

  return `${level} is too low for a tier the rule asks for. Use an item of a higher level, or accept a lower tier in the rule editor.`;
}

export function obstacleText(obstacle: Obstacle): string {
  return OBSTACLES[obstacle];
}

export function matchLevelText(level: MatchLevel): string {
  return MATCH_LEVELS[level];
}

export function actionText(action: HotkeyAction): string {
  return ACTIONS[action];
}

/**
 * What a lock means for the player's next click. The lock on an item that
 * should be augmented depends on more than the lock: see `augmentLockText`.
 */
export function lockText(lock: Exclude<Lock, 'useAugment'>, hotkeys: HotkeyNames): string {
  switch (lock) {
    case 'open':
      return 'Clicks on this item pass.';
    case 'needsCheck':
      return `Clicks are blocked until you check the item again (${hotkeys.check}).`;
    case 'done':
    case 'unreadable':
      return `Clicks on this item are blocked. Press ${hotkeys.unlock} over it to unlock it.`;
  }
}

/**
 * What the lock on an item that should be augmented means for the player's
 * next click, given whether that click would be blocked and what is believed
 * to be on the cursor.
 */
export function augmentLockText(blocked: boolean, hand: Hand): string {
  const held = hand.state === 'holding' ? ORBS[hand.orb] : null;

  if (blocked) {
    return held === null
      ? 'Clicks are blocked until you let go of Shift or pick up an orb.'
      : `Clicks are blocked: you picked up an ${held}.`;
  }

  return held === null
    ? 'Clicks on this item pass: you are taken to have switched to an Orb of Augmentation.'
    : `Clicks on this item pass: you picked up an ${held}.`;
}

export function noticeText(notice: Notice, hotkeys: HotkeyNames): string {
  switch (notice.type) {
    case 'nothingCopied':
      return 'The game copied nothing. Is the cursor over an item?';
    case 'orbLearned':
      return `Got it: that is where the ${ORBS[notice.orb]} is.`;
    case 'itemUnchanged':
      return `The item still read the same after your click. Press ${hotkeys.check} to check it. If this happens often, raise the wait in the settings.`;
    case 'unreadSpot':
      return `This spot is close to a guarded item and has not been read, so it may be part of that item. Press ${hotkeys.check} to check it.`;
    case 'unlocked':
      return 'Unlocked.';
    case 'nothingToUnlock':
      return 'No locked item here.';
    case 'profileUnusable':
      return 'Guarding cannot start: the active profile is missing or has problems.';
    case 'hotkeyInUse':
      return `That key is already used to: ${ACTIONS[notice.action].toLowerCase()} (${hotkeys[notice.action]}).`;
  }
}

/**
 * Why a profile cannot be used. `labelOf` turns a modifier identifier into
 * its display name.
 */
export function problemText(problem: Problem, labelOf: (family: string) => string): string {
  switch (problem.type) {
    case 'unknownBase':
      return `The base item "${problem.base}" is not in the modifier database.`;
    case 'noConditions':
      return 'The rule has no modifiers yet. Add at least one.';
    case 'emptyGroup':
      return 'A group is empty. Add a modifier to it or remove it.';
    case 'unknownModifier':
      return `"${problem.family}" cannot roll on this base item. Remove it or pick another modifier.`;
    case 'tierOutOfRange':
      return `${labelOf(problem.family)} has ${String(problem.tiers)} tiers, so tier ${String(problem.worstTier)} does not exist.`;
    case 'impossibleOnMagic':
      return 'No magic item can satisfy this rule: it asks for more than one prefix and one suffix, or for modifiers that exclude each other.';
  }
}
