import modDb from '../../../data/mod-db.json';
import type { ModDb } from '../backend/types';

import { searchFamilies, tierOf, tierSpan, tierText, tierValues } from './families';

const ghastly = (modDb as ModDb).bases.find((base) => base.id === 'ghastly-eye-jewel');
const families = ghastly?.families ?? [];
const ids = (query: string) => searchFamilies(families, query).map((family) => family.id);

describe('searchFamilies', () => {
  it('lists everything for an empty query', () => {
    expect(searchFamilies(families, '  ')).toEqual(families);
    expect(families.length).toBeGreaterThan(20);
  });

  it('needs every typed word, in any order, anywhere in a word', () => {
    expect(ids('phys minion')).toEqual(['MinionAddedPhysicalDamage']);
    expect(ids('MINION ATTACK SPEED')).toContain('MinionAttackAndCastSpeed');
    expect(ids('no such modifier')).toEqual([]);
  });

  it('finds a modifier by its affix name', () => {
    expect(ids('tempered')).toEqual(['MinionAddedPhysicalDamage']);
  });

  it('lists modifiers whose words start with what was typed first', () => {
    // "life" starts a word of "Minions Leech #% of Damage as Life", but is
    // only buried inside the identifiers of other modifiers.
    const found = ids('minion life');

    expect(found.slice(0, 3)).toEqual(expect.arrayContaining(['MinionLifeLeech']));
    expect(found.length).toBeGreaterThan(1);
  });
});

describe('tier descriptions', () => {
  const physical = families.find((family) => family.id === 'MinionAddedPhysicalDamage');

  it('names the accepted tiers', () => {
    expect(tierSpan(1, 5)).toBe('T1');
    expect(tierSpan(2, 5)).toBe('T1–2');
    expect(tierSpan(5, 5)).toBe('any tier');
    expect(tierSpan(1, 1)).toBe('T1');
  });

  it('shows the values a tier rolls', () => {
    const second = physical && tierOf(physical, 2);

    expect(second && tierText(second)).toBe(
      'Minions deal (18-21) to (24-27) additional Physical Damage',
    );
    expect(physical && tierOf(physical, 99)).toBeUndefined();
  });

  it('shows only the numbers where the wording is already on screen', () => {
    const tier = { tier: 1, modId: 'id', name: 'of Testing', requiredLevel: 1, weight: 1 };

    expect(tierValues({ ...tier, lines: ['Minions deal (18-21) to (24-27) Damage'] })).toBe(
      '(18-21), (24-27)',
    );
    expect(tierValues({ ...tier, lines: ['(4-6)% more Speed', 'Leech (0.3-0.5)% as Life'] })).toBe(
      '(4-6) / (0.3-0.5)',
    );
    expect(tierValues({ ...tier, lines: ['+1 to Level', 'Cannot be Blinded'] })).toBe(
      '1 / Cannot be Blinded',
    );
    expect(tierValues({ ...tier, lines: ['(-9--5) to Resistance'] })).toBe('(-9--5)');
  });
});
