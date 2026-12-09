import type { Base, Family, Rule } from '../backend/types';
import { tierOf, tierSpan, tierText, tierValues } from '../rules/families';
import { appendTo, focusOn, removeAt, replaceAt } from '../rules/tree';
import type { Condition, Group, Path } from '../rules/tree';

import { ModPicker } from './ModPicker';

interface RuleEditorProps {
  /** The base item the rule is for. */
  base: Base;
  rule: Rule;
  onChange: (rule: Rule) => void;
  /**
   * Tells, for each of the given rules, whether no magic item of the base
   * could satisfy it.
   */
  findImpossible: (rules: Rule[]) => Promise<boolean[]>;
}

/** What every node of the tree needs to know about the tree it is in. */
interface Tree extends RuleEditorProps {
  /**
   * The modifiers that could never be part of a match in one place of the
   * tree. `place` puts a candidate modifier there and says where it went.
   */
  findUnfit: (place: (family: Family) => Placement) => Promise<ReadonlySet<string>>;
}

interface Placement {
  rule: Rule;
  path: Path;
}

/** The rule as a tree of groups and modifier conditions that can be edited. */
export function RuleEditor(props: RuleEditorProps) {
  const { base, findImpossible } = props;

  const findUnfit: Tree['findUnfit'] = async (place) => {
    const narrowed = base.families.map((family) => {
      const { rule, path } = place(family);

      return focusOn(rule, path);
    });

    const impossible = await findImpossible(narrowed);
    const unfit = base.families.filter((_, index) => impossible[index] === true);

    return new Set(unfit.map((family) => family.id));
  };

  return (
    <div className="rule-tree">
      <Node tree={{ ...props, findUnfit }} node={props.rule} path={[]} />
    </div>
  );
}

interface NodeProps<T extends Rule = Rule> {
  tree: Tree;
  node: T;
  path: Path;
}

function Node({ tree, node, path }: NodeProps) {
  return node.type === 'mod' ? (
    <ConditionRow tree={tree} node={node} path={path} />
  ) : (
    <GroupBox tree={tree} node={node} path={path} />
  );
}

function condition(family: Family, worstTier: number): Condition {
  // A modifier with fewer tiers cannot keep a tier number it does not have.
  return { type: 'mod', family: family.id, worstTier: Math.min(worstTier, family.tiers.length) };
}

function GroupBox({ tree, node, path }: NodeProps<Group>) {
  const { rule, onChange } = tree;
  const isRoot = path.length === 0;
  const joiner = node.type === 'all' ? 'and' : 'or';
  const nested = node.type === 'all' ? 'any' : 'all';

  const setType = (type: Group['type']) => {
    onChange(replaceAt(rule, path, { ...node, type }));
  };

  return (
    <div className={`group group--${node.type}`}>
      <div className="group__head">
        <div className="segmented" role="group" aria-label="How many of these must match">
          <button
            type="button"
            aria-pressed={node.type === 'all'}
            onClick={() => {
              setType('all');
            }}
          >
            All of
          </button>
          <button
            type="button"
            aria-pressed={node.type === 'any'}
            onClick={() => {
              setType('any');
            }}
          >
            Any of
          </button>
        </div>

        {!isRoot && (
          <button
            type="button"
            className="quiet"
            onClick={() => {
              onChange(removeAt(rule, path));
            }}
          >
            Remove group
          </button>
        )}
      </div>

      <ul className="group__children">
        {node.rules.map((child, index) => (
          <li key={index} className="group__child">
            {index > 0 && <span className="group__joiner">{joiner}</span>}
            <Node tree={tree} node={child} path={[...path, index]} />
          </li>
        ))}
      </ul>

      <div className="group__add">
        <ModPicker
          families={tree.base.families}
          value={null}
          label="Add a modifier"
          placeholder="Add a modifier: start typing, e.g. “minion phys”"
          onPick={(family) => {
            onChange(appendTo(rule, path, condition(family, 1)));
          }}
          findUnfit={() =>
            tree.findUnfit((family) => ({
              rule: appendTo(rule, path, condition(family, 1)),
              path: [...path, node.rules.length],
            }))
          }
        />

        <button
          type="button"
          onClick={() => {
            onChange(appendTo(rule, path, { type: nested, rules: [] }));
          }}
        >
          Add “{nested} of” group
        </button>
      </div>
    </div>
  );
}

function ConditionRow({ tree, node, path }: NodeProps<Condition>) {
  const { rule, onChange } = tree;
  const family = tree.base.families.find((candidate) => candidate.id === node.family);
  const name = family?.label ?? node.family;
  const isRoot = path.length === 0;

  return (
    <div className="condition-row">
      {family === undefined ? (
        <span className="badge badge--unknown">unknown</span>
      ) : (
        <span className={`badge badge--${family.generation}`}>{family.generation}</span>
      )}

      <ModPicker
        families={tree.base.families}
        value={family ?? null}
        label="Modifier"
        placeholder={
          family === undefined
            ? `${node.family} cannot roll on this base item: pick another`
            : 'Type to search the modifiers'
        }
        onPick={(picked) => {
          onChange(replaceAt(rule, path, condition(picked, node.worstTier)));
        }}
        findUnfit={() =>
          tree.findUnfit((candidate) => ({
            rule: replaceAt(rule, path, condition(candidate, node.worstTier)),
            path,
          }))
        }
      />

      {family !== undefined && (
        <TierSelect
          family={family}
          worstTier={node.worstTier}
          onChange={(worstTier) => {
            onChange(replaceAt(rule, path, { ...node, worstTier }));
          }}
        />
      )}

      {!isRoot && (
        <button
          type="button"
          className="quiet"
          aria-label={`Remove ${name}`}
          title="Remove"
          onClick={() => {
            onChange(removeAt(rule, path));
          }}
        >
          ✕
        </button>
      )}
    </div>
  );
}

interface TierSelectProps {
  family: Family;
  worstTier: number;
  onChange: (worstTier: number) => void;
}

/** Chooses the worst tier of a modifier that is still accepted. */
function TierSelect({ family, worstTier, onChange }: TierSelectProps) {
  const count = family.tiers.length;
  const chosen = tierOf(family, worstTier);

  return (
    <div className="tier">
      <select
        aria-label={`Accepted tiers of ${family.label}`}
        title={chosen === undefined ? undefined : tierText(chosen)}
        value={worstTier}
        onChange={(event) => {
          onChange(Number(event.target.value));
        }}
      >
        {chosen === undefined && (
          <option value={worstTier} disabled>
            {`Tier ${String(worstTier)} does not exist`}
          </option>
        )}

        {family.tiers.map((tier) => (
          <option key={tier.tier} value={tier.tier}>
            {`${tierSpan(tier.tier, count)} · ${tier.tier > 1 ? 'at least ' : ''}${tierValues(tier)}`}
          </option>
        ))}
      </select>

      {chosen !== undefined && chosen.requiredLevel > 1 && (
        <span className="tier__level">item level {chosen.requiredLevel}+</span>
      )}
    </div>
  );
}
