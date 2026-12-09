/** Looking modifiers up and describing them. */

import type { Family, Tier } from '../backend/types';

/**
 * The modifiers matching what the player typed, best matches first.
 *
 * Every word typed must appear somewhere in the modifier's wording, one of
 * its affix names or its identifier. Modifiers in which a typed word starts a
 * word of the wording are listed first; otherwise the given order is kept.
 */
export function searchFamilies(families: readonly Family[], query: string): Family[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);

  if (words.length === 0) {
    return [...families];
  }

  const ranked = families.flatMap((family) => {
    const label = family.label.toLowerCase();
    const everything = [label, family.id, ...family.tiers.map((tier) => tier.name)]
      .join(' ')
      .toLowerCase();

    if (!words.every((word) => everything.includes(word))) {
      return [];
    }

    const labelWords = label.split(/[^a-z]+/);
    const score = words.filter((word) => labelWords.some((start) => start.startsWith(word))).length;

    return [{ family, score }];
  });

  // `sort` is stable, so equally good matches stay in their given order.
  ranked.sort((a, b) => b.score - a.score);

  return ranked.map((entry) => entry.family);
}

/** The values a tier rolls, for example `(18-21) to (24-27)`, on one line. */
export function tierText(tier: Tier): string {
  return tier.lines.join(' / ');
}

const ROLL = /\(-?\d+(?:\.\d+)?-{1,2}\d+(?:\.\d+)?\)|\d+(?:\.\d+)?/g;

/**
 * Only the numbers a tier rolls, for example `(18-21), (24-27)`, for places
 * where the wording is already shown. Lines are separated by ` / `; a line
 * without numbers is given in full.
 */
export function tierValues(tier: Tier): string {
  return tier.lines.map((line) => line.match(ROLL)?.join(', ') ?? line).join(' / ');
}

/**
 * The tiers a condition accepts as short text: `T1`, `T1–2` or `any tier`.
 *
 * `worstTier` is the worst tier accepted and `tierCount` how many exist.
 */
export function tierSpan(worstTier: number, tierCount: number): string {
  if (worstTier <= 1) {
    return 'T1';
  }

  return worstTier >= tierCount ? 'any tier' : `T1–${String(worstTier)}`;
}

/** The tier of `family` numbered `tier`, if it has one. */
export function tierOf(family: Family, tier: number): Tier | undefined {
  return family.tiers.find((candidate) => candidate.tier === tier);
}
