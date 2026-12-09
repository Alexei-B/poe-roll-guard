import type { Advice, ConditionReport, ModReport } from '../backend/types';

import {
  OUT_OF_REACH,
  matchLevelText,
  obstacleText,
  outOfReachText,
  verdictText,
} from './messages';

interface AdviceViewProps {
  advice: Advice;
  /**
   * `full` lists every condition of the rule; `compact` leaves the conditions
   * out, for the overlay, where space is short.
   */
  detail: 'full' | 'compact';
}

/** The advisor's judgement of an item. */
export function AdviceView({ advice, detail }: AdviceViewProps) {
  const judged = advice.obstacle === null && advice.verdict !== 'transmute';

  const tone = advice.outOfReach ? 'out-of-reach' : advice.verdict;

  return (
    <section className={`advice advice--${tone}`} aria-label="Verdict">
      <p className="advice__verdict">
        {advice.outOfReach ? OUT_OF_REACH : verdictText(advice.verdict)}
      </p>

      {advice.outOfReach && (
        <>
          <p className="advice__obstacle">{outOfReachText(advice.itemLevel)}</p>

          <ul className="shortfalls" aria-label="What the item level rules out">
            {advice.conditions.map((condition) => (
              <Shortfall key={condition.family} condition={condition} />
            ))}
          </ul>
        </>
      )}

      <p className="advice__item">
        <span className="advice__name">{advice.itemName}</span>
        {judged && (
          <span className={`match match--${advice.matchLevel}`}>
            {matchLevelText(advice.matchLevel)}
          </span>
        )}
      </p>

      {advice.obstacle !== null && (
        <p className="advice__obstacle">{obstacleText(advice.obstacle)}</p>
      )}

      {advice.mods.length > 0 && (
        <ul className="mods" aria-label="Modifiers on the item">
          {advice.mods.map((mod, index) => (
            <ModLine key={index} mod={mod} />
          ))}
        </ul>
      )}

      {advice.completions.length > 0 && (
        <p className="advice__completions">
          <span className="advice__lead">The open slot could roll: </span>
          {advice.completions.join(' · ')}
        </p>
      )}

      {detail === 'full' && advice.conditions.length > 0 && (
        <ul className="conditions" aria-label="Conditions of the rule">
          {advice.conditions.map((condition) => (
            <ConditionLine key={condition.family} condition={condition} />
          ))}
        </ul>
      )}
    </section>
  );
}

function ModLine({ mod }: { mod: ModReport }) {
  const tier = mod.tier === null ? '?' : `T${String(mod.tier)}`;

  return (
    <li className={mod.wanted ? 'mod mod--wanted' : 'mod'}>
      <span className={`badge badge--${mod.generation}`}>{mod.generation}</span>
      <span className="mod__tier">{tier}</span>
      <span className="mod__text">
        {mod.lines.join(' / ')}
        {mod.gameTierDiffers !== null && (
          <span className="mod__note"> (the game calls it tier {mod.gameTierDiffers})</span>
        )}
      </span>
      {mod.wanted && <span className="mod__mark">wanted</span>}
    </li>
  );
}

/** A condition no roll can meet, because the item's level is too low for it. */
function Shortfall({ condition }: { condition: ConditionReport }) {
  if (condition.needsItemLevel === null) {
    return null;
  }

  return (
    <li className="shortfall">
      <span className="shortfall__label">{condition.label}</span>
      <span className="shortfall__levels">
        {wantedTiers(condition)} needs item level {condition.needsItemLevel}
      </span>
    </li>
  );
}

function wantedTiers(condition: ConditionReport): string {
  return condition.worstTier === 1 ? 'T1' : `T${String(condition.worstTier)} or better`;
}

function ConditionLine({ condition }: { condition: ConditionReport }) {
  const wanted = wantedTiers(condition);
  const tooLow = !condition.met && condition.heldTier !== null;

  return (
    <li className={condition.met ? 'condition condition--met' : 'condition'}>
      <span className="condition__state">{condition.met ? 'Met' : 'Not met'}</span>
      <span className="condition__label">{condition.label}</span>
      <span className="condition__tier">
        {wanted}
        {tooLow && `, has T${String(condition.heldTier)}`}
      </span>
    </li>
  );
}
