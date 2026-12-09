import { useEffect, useState } from 'react';

import type { Backend } from '../backend';
import type { Advice, Profile } from '../backend/types';
import { AdviceView } from '../shared/AdviceView';
import { messageOf } from '../shared/errors';

interface TestPanelProps {
  backend: Backend;
  /** The profile as it is being edited, saved or not. */
  profile: Profile;
}

/** The judgement of one pasted text, or the reason there is none. */
type Outcome = { text: string; advice: Advice } | { text: string; error: string };

/** Tries the rule out on item text pasted from the game. */
export function TestPanel({ backend, profile }: TestPanelProps) {
  const [text, setText] = useState('');
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const isEmpty = text.trim() === '';

  useEffect(() => {
    if (isEmpty) {
      return;
    }

    let outdated = false;

    const show = (result: Outcome) => {
      if (!outdated) {
        setOutcome(result);
      }
    };

    backend.evaluateItem(text, profile).then(
      (advice) => {
        show({ text, advice });
      },
      (error: unknown) => {
        show({ text, error: messageOf(error) });
      },
    );

    return () => {
      outdated = true;
    };
  }, [backend, text, profile, isEmpty]);

  // An outcome for other text is on its way out; showing it would mislead.
  const current = !isEmpty && outcome?.text === text ? outcome : null;

  return (
    <section className="panel" aria-labelledby="test-heading">
      <h2 id="test-heading">Try it on an item</h2>
      <p className="hint">
        Hover an item in the game, press Ctrl+C, and paste it here to see how this rule judges it.
        Nothing here touches the game.
      </p>

      <textarea
        className="test__text"
        aria-label="Item text copied from the game"
        placeholder="Item Class: Abyss Jewels…"
        rows={6}
        spellCheck={false}
        value={text}
        onChange={(event) => {
          setText(event.target.value);
        }}
      />

      {current !== null && 'advice' in current && (
        <AdviceView advice={current.advice} detail="full" />
      )}

      {current !== null && 'error' in current && (
        <p className="problem" role="alert">
          {current.error}
        </p>
      )}
    </section>
  );
}
