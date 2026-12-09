import type { Rule } from '../backend/types';

import { appendTo, conditionsOf, describeRule, focusOn, nodeAt, removeAt, replaceAt } from './tree';
import type { Condition } from './tree';

const mod = (family: string, worstTier = 1): Condition => ({ type: 'mod', family, worstTier });

/** `a AND (b OR c)` */
const RULE: Rule = {
  type: 'all',
  rules: [mod('a', 2), { type: 'any', rules: [mod('b'), mod('c')] }],
};

describe('nodeAt', () => {
  it('follows the path from the root', () => {
    expect(nodeAt(RULE, [])).toBe(RULE);
    expect(nodeAt(RULE, [0])).toEqual(mod('a', 2));
    expect(nodeAt(RULE, [1, 1])).toEqual(mod('c'));
  });

  it('finds nothing where the path leads nowhere', () => {
    expect(nodeAt(RULE, [5])).toBeUndefined();
    expect(nodeAt(RULE, [0, 0])).toBeUndefined();
  });
});

describe('replaceAt', () => {
  it('swaps one node and leaves the original tree alone', () => {
    const changed = replaceAt(RULE, [1, 0], mod('x'));

    expect(nodeAt(changed, [1, 0])).toEqual(mod('x'));
    expect(nodeAt(changed, [0])).toBe(nodeAt(RULE, [0]));
    expect(nodeAt(RULE, [1, 0])).toEqual(mod('b'));
  });

  it('replaces the whole tree for the empty path', () => {
    expect(replaceAt(RULE, [], mod('x'))).toEqual(mod('x'));
  });
});

describe('removeAt', () => {
  it('removes a node from its group', () => {
    expect(removeAt(RULE, [1, 0])).toEqual({
      type: 'all',
      rules: [mod('a', 2), { type: 'any', rules: [mod('c')] }],
    });
  });

  it('never removes the root', () => {
    expect(removeAt(RULE, [])).toBe(RULE);
  });
});

describe('appendTo', () => {
  it('adds to the end of the group', () => {
    expect(nodeAt(appendTo(RULE, [1], mod('d')), [1, 2])).toEqual(mod('d'));
  });

  it('changes nothing when the path is not a group', () => {
    expect(appendTo(RULE, [0], mod('d'))).toBe(RULE);
  });
});

describe('focusOn', () => {
  it('replaces an "any" group by the chosen branch', () => {
    expect(focusOn(RULE, [1, 1])).toEqual({ type: 'all', rules: [mod('a', 2), mod('c')] });
  });

  it('keeps every member of an "all" group', () => {
    expect(focusOn(RULE, [0])).toEqual(RULE);
  });

  it('narrows nested groups all the way down', () => {
    const nested: Rule = {
      type: 'any',
      rules: [mod('a'), { type: 'all', rules: [mod('b'), { type: 'any', rules: [mod('c')] }] }],
    };

    expect(focusOn(nested, [1, 1, 0])).toEqual({ type: 'all', rules: [mod('b'), mod('c')] });
  });
});

describe('conditionsOf', () => {
  it('lists the conditions in reading order', () => {
    expect(conditionsOf(RULE).map((condition) => condition.family)).toEqual(['a', 'b', 'c']);
  });
});

describe('describeRule', () => {
  const name = (condition: Condition) => condition.family.toUpperCase();

  it('brackets nested groups only', () => {
    expect(describeRule(RULE, name)).toBe('A AND (B OR C)');
  });

  it('leaves out brackets around a single rule', () => {
    const rule: Rule = { type: 'all', rules: [mod('a'), { type: 'any', rules: [mod('b')] }] };

    expect(describeRule(rule, name)).toBe('A AND B');
  });

  it('points out empty groups', () => {
    expect(describeRule({ type: 'all', rules: [] }, name)).toBe('(empty group)');
  });
});
