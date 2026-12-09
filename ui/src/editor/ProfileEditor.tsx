import { useEffect, useState } from 'react';

import type { Backend } from '../backend';
import type { ModDb, Problem, Profile, Rule } from '../backend/types';
import { tierSpan } from '../rules/families';
import { describeRule } from '../rules/tree';
import { problemText } from '../shared/messages';

import { ConfirmButton } from './ConfirmButton';
import { RuleEditor } from './RuleEditor';
import { TestPanel } from './TestPanel';

interface ProfileEditorProps {
  backend: Backend;
  db: ModDb;
  profile: Profile;
  /** Whether this is the profile the guard uses. */
  inUse: boolean;
  onChange: (profile: Profile) => void;
  onUse: () => void;
  onDuplicate: () => void;
  onDelete: () => void;
}

/** Edits one profile: its name, base item and rule. */
export function ProfileEditor({
  backend,
  db,
  profile,
  inUse,
  onChange,
  onUse,
  onDuplicate,
  onDelete,
}: ProfileEditorProps) {
  const base = db.bases.find((candidate) => candidate.id === profile.base);
  const problems = useProblems(backend, profile);

  const labelOf = (family: string) =>
    base?.families.find((candidate) => candidate.id === family)?.label ?? family;

  const summary = describeRule(profile.rule, (condition) => {
    const family = base?.families.find((candidate) => candidate.id === condition.family);
    const tiers = family === undefined ? '?' : tierSpan(condition.worstTier, family.tiers.length);

    return `${labelOf(condition.family)} [${tiers}]`;
  });

  const findImpossible = async (rules: Rule[]) => {
    const lists = await backend.validateProfiles(rules.map((rule) => ({ ...profile, rule })));

    return lists.map((list) => list.some((problem) => problem.type === 'impossibleOnMagic'));
  };

  return (
    <div className="profile">
      <section className="panel" aria-labelledby="profile-heading">
        <div className="panel__head">
          <h2 id="profile-heading">Profile</h2>

          <div className="panel__actions">
            {inUse ? (
              <span className="tag tag--on">In use</span>
            ) : (
              <button type="button" onClick={onUse}>
                Use this profile
              </button>
            )}
            <button type="button" className="quiet" onClick={onDuplicate}>
              Duplicate
            </button>
            <ConfirmButton label="Delete" confirmLabel="Really delete?" onConfirm={onDelete} />
          </div>
        </div>

        <div className="fields">
          <label className="field">
            <span>Name</span>
            <input
              type="text"
              value={profile.name}
              onChange={(event) => {
                onChange({ ...profile, name: event.target.value });
              }}
            />
          </label>

          <label className="field">
            <span>Base item</span>
            <select
              value={profile.base}
              onChange={(event) => {
                onChange({ ...profile, base: event.target.value });
              }}
            >
              {base === undefined && <option value={profile.base}>{profile.base} (unknown)</option>}

              {db.bases.map((candidate) => (
                <option key={candidate.id} value={candidate.id}>
                  {candidate.name}
                </option>
              ))}
            </select>
          </label>
        </div>
      </section>

      <section className="panel" aria-labelledby="rule-heading">
        <h2 id="rule-heading">Rule</h2>
        <p className="summary" aria-label="The rule in one line">
          {summary}
        </p>

        {problems.length > 0 && (
          <ul className="problems" aria-label="Problems with this rule">
            {problems.map((problem, index) => (
              <li key={index} className="problem">
                {problemText(problem, labelOf)}
              </li>
            ))}
          </ul>
        )}

        {base !== undefined && (
          <RuleEditor
            base={base}
            rule={profile.rule}
            onChange={(rule) => {
              onChange({ ...profile, rule });
            }}
            findImpossible={findImpossible}
          />
        )}
      </section>

      <TestPanel backend={backend} profile={profile} />
    </div>
  );
}

/**
 * What is wrong with a profile, according to the backend. While an edited
 * profile is being checked, the problems of the version before it stay up.
 */
function useProblems(backend: Backend, profile: Profile): Problem[] {
  const [problems, setProblems] = useState<Problem[]>([]);

  useEffect(() => {
    let outdated = false;

    void backend.validateProfiles([profile]).then(([found = []]) => {
      if (!outdated) {
        setProblems(found);
      }
    });

    return () => {
      outdated = true;
    };
  }, [backend, profile]);

  return problems;
}
