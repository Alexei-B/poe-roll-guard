import { buildModDb, spawnWeight, stripGlossaryMarkup, toLabel } from './mod-db.ts';
import type { RawBaseItem, RawMod } from './mod-db.ts';

function rawMod(overrides: Partial<RawMod>): RawMod {
  return {
    domain: 'abyss_jewel',
    generation_type: 'prefix',
    groups: ['Damage'],
    is_essence_only: false,
    name: 'Sharp',
    required_level: 1,
    spawn_weights: [{ tag: 'default', weight: 100 }],
    stats: [{ id: 'damage', min: 1, max: 2 }],
    text: 'Adds (1-2) Damage',
    type: 'AddedDamage',
    ...overrides,
  };
}

const JEWEL: RawBaseItem = {
  domain: 'abyss_jewel',
  item_class: 'AbyssJewel',
  name: 'Ghastly Eye Jewel',
  release_state: 'released',
  tags: ['abyss_jewel_summoner', 'default'],
};

describe('stripGlossaryMarkup', () => {
  it('keeps the text the game displays', () => {
    expect(stripGlossaryMarkup('[Minion|Minions] deal extra [Physical] Damage')).toBe(
      'Minions deal extra Physical Damage',
    );
  });
});

describe('toLabel', () => {
  it('replaces ranges and numbers with #', () => {
    const lines = ['Minions deal (9-12) to (15-18) additional Physical Damage', '+3% to Block'];

    expect(toLabel(lines)).toBe('Minions deal # to # additional Physical Damage / +#% to Block');
  });
});

describe('spawnWeight', () => {
  it('uses the first entry whose tag the item has', () => {
    const mod = rawMod({
      spawn_weights: [
        { tag: 'abyss_jewel_melee', weight: 500 },
        { tag: 'abyss_jewel_summoner', weight: 0 },
        { tag: 'default', weight: 100 },
      ],
    });

    expect(spawnWeight(mod, JEWEL.tags)).toBe(0);
    expect(spawnWeight(mod, ['abyss_jewel_melee', 'default'])).toBe(500);
    expect(spawnWeight(mod, ['unrelated'])).toBe(0);
  });
});

describe('buildModDb', () => {
  it('groups mods of one type into tiers, best first', () => {
    const db = buildModDb(
      {
        low: rawMod({ name: 'Sharp', required_level: 1 }),
        high: rawMod({
          name: 'Flaring',
          required_level: 83,
          stats: [{ id: 'damage', min: 5, max: 9 }],
          text: 'Adds (5-9) [Damage]',
        }),
      },
      { jewel: JEWEL },
      'test',
    );

    expect(db.bases).toHaveLength(1);
    expect(db.bases[0]).toMatchObject({
      id: 'ghastly-eye-jewel',
      name: 'Ghastly Eye Jewel',
      itemClass: 'Abyss Jewels',
    });

    const [family] = db.bases[0]?.families ?? [];

    expect(family).toMatchObject({
      id: 'AddedDamage',
      generation: 'prefix',
      label: 'Adds # Damage',
    });
    expect(family?.tiers.map((tier) => [tier.tier, tier.name, tier.lines])).toEqual([
      [1, 'Flaring', ['Adds (5-9) Damage']],
      [2, 'Sharp', ['Adds (1-2) Damage']],
    ]);
  });

  it('leaves out mods that cannot roll on the base', () => {
    const db = buildModDb(
      {
        rollable: rawMod({ type: 'Rollable' }),
        otherDomain: rawMod({ type: 'OtherDomain', domain: 'item' }),
        essence: rawMod({ type: 'Essence', is_essence_only: true }),
        corrupted: rawMod({ type: 'Corrupted', generation_type: 'corrupted' }),
        unweighted: rawMod({ type: 'Unweighted', spawn_weights: [{ tag: 'default', weight: 0 }] }),
        hidden: rawMod({ type: 'Hidden', text: null }),
      },
      { jewel: JEWEL },
      'test',
    );

    expect(db.bases[0]?.families.map((family) => family.id)).toEqual(['Rollable']);
  });

  it('leaves out bases that are unreleased, unsupported or have no mods', () => {
    const mods = { mod: rawMod({}) };
    const db = buildModDb(
      mods,
      {
        unreleased: { ...JEWEL, name: 'Unreleased Jewel', release_state: 'unreleased' },
        ring: { ...JEWEL, name: 'Ring', item_class: 'Ring' },
        modless: { ...JEWEL, name: 'Modless Jewel', tags: [] },
      },
      'test',
    );

    expect(db.bases).toEqual([]);
  });

  it('refuses a mod type that is both a prefix and a suffix', () => {
    const mods = {
      prefix: rawMod({ generation_type: 'prefix' }),
      suffix: rawMod({ generation_type: 'suffix' }),
    };

    expect(() => buildModDb(mods, { jewel: JEWEL }, 'test')).toThrow(/mixes prefixes and suffixes/);
  });
});
