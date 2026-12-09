/**
 * Pure transformation from RePoE's raw game-data exports into the compact mod
 * database that ships with the app. Kept free of I/O so it can be unit tested.
 */

/** A modifier as exported by RePoE's `mods.json` (only the fields we read). */
export interface RawMod {
  domain: string;
  generation_type: string;
  groups: string[];
  is_essence_only: boolean;
  name: string;
  required_level: number;
  spawn_weights: { tag: string; weight: number }[];
  stats: { id: string; min: number; max: number }[];
  text: string | null;
  type: string;
}

/** A base item as exported by RePoE's `base_items.json` (only the fields we read). */
export interface RawBaseItem {
  domain: string;
  item_class: string;
  name: string;
  release_state: string;
  tags: string[];
}

export type Generation = 'prefix' | 'suffix';

/** One rollable tier of a modifier family. Tier 1 is the best. */
export interface Tier {
  tier: number;
  modId: string;
  /** The affix name the game shows, e.g. "Annealed" or "of Stifling". */
  name: string;
  /** Minimum item level at which this tier can roll. */
  requiredLevel: number;
  /** Spawn weight on this base; always greater than zero. */
  weight: number;
  /** Stat lines with roll ranges, e.g. "Minions deal (9-12) to (15-18) additional Physical Damage". */
  lines: string[];
}

/** All tiers of one modifier on one base. */
export interface Family {
  /** RePoE's mod `type`, shared by every tier of the modifier. */
  id: string;
  generation: Generation;
  /** Mod groups; an item cannot hold two modifiers that share a group. */
  groups: string[];
  /** Human readable name with numbers replaced by `#`. */
  label: string;
  tiers: Tier[];
}

export interface BaseEntry {
  id: string;
  name: string;
  /** Item class exactly as the game prints it on the `Item Class:` line. */
  itemClass: string;
  families: Family[];
}

export interface ModDb {
  schemaVersion: 1;
  source: string;
  bases: BaseEntry[];
}

/** RePoE item class id -> the text the game prints after `Item Class: `. */
export const SUPPORTED_ITEM_CLASSES: Readonly<Record<string, string>> = {
  AbyssJewel: 'Abyss Jewels',
};

const RANGE = /\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)/g;
const NUMBER = /\d+(?:\.\d+)?/g;

/** Replaces `[Key|Shown]` and `[Shown]` glossary markup with the text the game displays. */
export function stripGlossaryMarkup(text: string): string {
  return text.replace(/\[(?:[^\]|]*\|)?([^\]|]*)\]/g, '$1');
}

/** Replaces every roll range and literal number with `#`. */
export function toLabel(lines: readonly string[]): string {
  return lines.map((line) => line.replace(RANGE, '#').replace(NUMBER, '#')).join(' / ');
}

/**
 * Spawn weight of a mod on an item with the given tags. The game walks the
 * weight list in order and uses the first entry whose tag the item has.
 */
export function spawnWeight(mod: RawMod, tags: readonly string[]): number {
  for (const entry of mod.spawn_weights) {
    if (tags.includes(entry.tag)) {
      return entry.weight;
    }
  }

  return 0;
}

function slug(name: string): string {
  return name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
}

function isGeneration(value: string): value is Generation {
  return value === 'prefix' || value === 'suffix';
}

/** Orders mods best-first: highest level requirement, then highest roll. */
function compareBestFirst(a: RawMod, b: RawMod): number {
  if (a.required_level !== b.required_level) {
    return b.required_level - a.required_level;
  }

  const best = (mod: RawMod): number =>
    mod.stats.reduce((sum, stat) => sum + Math.max(stat.min, stat.max), 0);

  return best(b) - best(a);
}

function buildFamilies(base: RawBaseItem, mods: Readonly<Record<string, RawMod>>): Family[] {
  const byType = new Map<string, { id: string; mod: RawMod }[]>();

  for (const [id, mod] of Object.entries(mods)) {
    if (
      mod.domain !== base.domain ||
      !isGeneration(mod.generation_type) ||
      mod.is_essence_only ||
      mod.text === null ||
      spawnWeight(mod, base.tags) <= 0
    ) {
      continue;
    }

    const members = byType.get(mod.type) ?? [];
    members.push({ id, mod });
    byType.set(mod.type, members);
  }

  const families: Family[] = [];

  for (const [type, members] of byType) {
    members.sort((a, b) => compareBestFirst(a.mod, b.mod) || a.id.localeCompare(b.id));
    const first = members[0];

    if (first === undefined || !isGeneration(first.mod.generation_type)) {
      continue;
    }

    const generation = first.mod.generation_type;

    if (members.some(({ mod }) => mod.generation_type !== generation)) {
      throw new Error(`Mod type ${type} mixes prefixes and suffixes on ${base.name}`);
    }

    const tiers = members.map(({ id, mod }, index): Tier => ({
      tier: index + 1,
      modId: id,
      name: mod.name,
      requiredLevel: mod.required_level,
      weight: spawnWeight(mod, base.tags),
      lines: stripGlossaryMarkup(mod.text ?? '').split('\n'),
    }));

    const groups = [...new Set(members.flatMap(({ mod }) => mod.groups))].sort();

    families.push({
      id: type,
      generation,
      groups,
      label: toLabel(tiers[0]?.lines ?? []),
      tiers,
    });
  }

  return families.sort(
    (a, b) =>
      a.generation.localeCompare(b.generation) ||
      a.label.localeCompare(b.label) ||
      a.id.localeCompare(b.id),
  );
}

/** Builds the shipped mod database from RePoE's raw exports. */
export function buildModDb(
  mods: Readonly<Record<string, RawMod>>,
  baseItems: Readonly<Record<string, RawBaseItem>>,
  source: string,
): ModDb {
  const bases: BaseEntry[] = [];

  for (const base of Object.values(baseItems)) {
    const itemClass = SUPPORTED_ITEM_CLASSES[base.item_class];

    if (itemClass === undefined || base.release_state !== 'released') {
      continue;
    }

    const families = buildFamilies(base, mods);

    if (families.length > 0) {
      bases.push({ id: slug(base.name), name: base.name, itemClass, families });
    }
  }
  bases.sort((a, b) => a.name.localeCompare(b.name));

  return { schemaVersion: 1, source, bases };
}
