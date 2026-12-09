/**
 * Pure operations on rule trees. A rule is never changed in place: every
 * operation returns a new tree that shares the untouched branches.
 */

import type { Rule } from '../backend/types';

/** A condition on one modifier. */
export type Condition = Extract<Rule, { type: 'mod' }>;

/** A group of rules of which all, or any one, must hold. */
export type Group = Exclude<Rule, Condition>;

/** Where a node sits in a tree: the child index to follow at each level. */
export type Path = readonly number[];

export function isGroup(rule: Rule): rule is Group {
  return rule.type !== 'mod';
}

/** The node at `path`, if the path leads to one. */
export function nodeAt(rule: Rule, path: Path): Rule | undefined {
  let node: Rule | undefined = rule;

  for (const index of path) {
    if (node === undefined || !isGroup(node)) {
      return undefined;
    }

    node = node.rules[index];
  }

  return node;
}

/** The tree with the node at `path` swapped for `replacement`. */
export function replaceAt(rule: Rule, path: Path, replacement: Rule): Rule {
  const [index, ...rest] = path;

  if (index === undefined) {
    return replacement;
  }

  if (!isGroup(rule)) {
    return rule;
  }

  const rules = rule.rules.map((child, position) =>
    position === index ? replaceAt(child, rest, replacement) : child,
  );

  return { ...rule, rules };
}

/** The tree without the node at `path`. The root cannot be removed. */
export function removeAt(rule: Rule, path: Path): Rule {
  const index = path.at(-1);
  const parentPath = path.slice(0, -1);
  const parent = nodeAt(rule, parentPath);

  if (index === undefined || parent === undefined || !isGroup(parent)) {
    return rule;
  }

  const rules = parent.rules.filter((_, position) => position !== index);

  return replaceAt(rule, parentPath, { ...parent, rules });
}

/** The tree with `child` added to the end of the group at `groupPath`. */
export function appendTo(rule: Rule, groupPath: Path, child: Rule): Rule {
  const group = nodeAt(rule, groupPath);

  if (group === undefined || !isGroup(group)) {
    return rule;
  }

  return replaceAt(rule, groupPath, { ...group, rules: [...group.rules, child] });
}

/**
 * The tree as it reads once the node at `path` has been chosen: every "any"
 * group on the way to the node is replaced by the branch leading to it.
 *
 * A node can only ever contribute to a match if this narrowed tree can be
 * satisfied, which is how the modifier picker recognises modifiers that
 * would be dead weight in a rule.
 */
export function focusOn(rule: Rule, path: Path): Rule {
  const [index, ...rest] = path;

  if (index === undefined || !isGroup(rule)) {
    return rule;
  }

  const child = rule.rules[index];

  if (child === undefined) {
    return rule;
  }

  const focused = focusOn(child, rest);

  if (rule.type === 'any') {
    return focused;
  }

  const rules = rule.rules.map((other, position) => (position === index ? focused : other));

  return { ...rule, rules };
}

/** Every condition in the tree, in reading order. */
export function conditionsOf(rule: Rule): Condition[] {
  return isGroup(rule) ? rule.rules.flatMap(conditionsOf) : [rule];
}

/**
 * The rule as one line of text, for example `A AND (B OR C)`.
 *
 * `nameOf` supplies the text for each condition.
 */
export function describeRule(rule: Rule, nameOf: (condition: Condition) => string): string {
  return describe(rule, nameOf, true);
}

function describe(rule: Rule, nameOf: (condition: Condition) => string, isRoot: boolean): string {
  if (!isGroup(rule)) {
    return nameOf(rule);
  }

  if (rule.rules.length === 0) {
    return '(empty group)';
  }

  const joiner = rule.type === 'all' ? ' AND ' : ' OR ';
  const text = rule.rules.map((child) => describe(child, nameOf, false)).join(joiner);
  const needsBrackets = !isRoot && rule.rules.length > 1;

  return needsBrackets ? `(${text})` : text;
}
