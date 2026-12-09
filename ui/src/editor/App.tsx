import { useEffect, useState } from 'react';

import type { Backend } from '../backend';
import type { Config, ModDb, Profile, Snapshot } from '../backend/types';
import { messageOf } from '../shared/errors';
import { unsubscribeLater, useSnapshot } from '../shared/useSnapshot';

import { addProfile, emptyProfile, removeProfile, replaceProfile, sameConfig } from './config';
import { ProfileEditor } from './ProfileEditor';
import { SettingsPanel } from './SettingsPanel';

interface AppProps {
  backend: Backend;
  db: ModDb;
  initialConfig: Config;
  initialSnapshot: Snapshot;
}

/** What the main area shows: one profile, or the settings. */
type View = { kind: 'profile'; id: string | null } | { kind: 'settings' };

/**
 * The rule editor window. Edits are made to a draft of the configuration and
 * reach the running guard only when they are saved.
 */
export function App({ backend, db, initialConfig, initialSnapshot }: AppProps) {
  const snapshot = useSnapshot(backend, initialSnapshot);
  const [saved, setSaved] = useState(initialConfig);
  const [draft, setDraft] = useState(initialConfig);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [view, setView] = useState<View>({ kind: 'profile', id: initialConfig.activeProfile });

  useEffect(() => {
    const subscription = backend.onConfig((config) => {
      setSaved(config);

      // The backend changes the configuration itself when a key is bound.
      // Unsaved edits to everything else are kept.
      setDraft((current) => ({
        ...current,
        settings: { ...current.settings, hotkeys: config.settings.hotkeys },
      }));
    });

    return unsubscribeLater(subscription);
  }, [backend]);

  const dirty = !sameConfig(saved, draft);
  const selected =
    view.kind === 'profile' ? draft.profiles.find((profile) => profile.id === view.id) : undefined;

  const save = () => {
    backend.saveConfig(draft).then(
      (stored) => {
        setSaved(stored);
        setSaveError(null);

        // Edits made while the save was under way are not thrown away.
        setDraft((current) => (current === draft ? stored : current));
      },
      (error: unknown) => {
        setSaveError(messageOf(error));
      },
    );
  };

  const add = (profile: Profile) => {
    setDraft(addProfile(draft, profile));
    setView({ kind: 'profile', id: profile.id });
  };

  const remove = (id: string) => {
    const next = removeProfile(draft, id);

    setDraft(next);
    setView({ kind: 'profile', id: next.activeProfile });
  };

  return (
    <div className="app">
      <header className="top">
        <h1>Roll Guard</h1>
        <GuardStatus backend={backend} snapshot={snapshot} />

        <div className="top__save">
          {saveError !== null && (
            <span className="problem" role="alert">
              Could not save: {saveError}
            </span>
          )}

          {dirty && <span className="tag">Unsaved changes</span>}

          <button
            type="button"
            className="quiet"
            disabled={!dirty}
            onClick={() => {
              setDraft(saved);
              setSaveError(null);
            }}
          >
            Discard
          </button>
          <button type="button" className="primary" disabled={!dirty} onClick={save}>
            Save
          </button>
        </div>
      </header>

      <nav className="side" aria-label="Profiles and settings">
        <h2>Profiles</h2>

        <ul className="side__list">
          {draft.profiles.map((profile) => (
            <li key={profile.id}>
              <button
                type="button"
                className="side__item"
                aria-current={selected?.id === profile.id ? 'page' : undefined}
                onClick={() => {
                  setView({ kind: 'profile', id: profile.id });
                }}
              >
                <span className="side__name">{profile.name || 'Unnamed profile'}</span>
                {draft.activeProfile === profile.id && <span className="tag tag--on">In use</span>}
              </button>
            </li>
          ))}
        </ul>

        <button
          type="button"
          onClick={() => {
            add(emptyProfile(crypto.randomUUID(), selected?.base ?? db.bases[0]?.id ?? ''));
          }}
        >
          New profile
        </button>

        <button
          type="button"
          className="side__item side__settings"
          aria-current={view.kind === 'settings' ? 'page' : undefined}
          onClick={() => {
            setView({ kind: 'settings' });
          }}
        >
          Settings
        </button>
      </nav>

      <main className="main">
        {view.kind === 'settings' && (
          <SettingsPanel
            backend={backend}
            settings={draft.settings}
            snapshot={snapshot}
            onChange={(settings) => {
              setDraft({ ...draft, settings });
            }}
          />
        )}

        {selected !== undefined && (
          <ProfileEditor
            key={selected.id}
            backend={backend}
            db={db}
            profile={selected}
            inUse={draft.activeProfile === selected.id}
            onChange={(profile) => {
              setDraft(replaceProfile(draft, profile));
            }}
            onUse={() => {
              setDraft({ ...draft, activeProfile: selected.id });
            }}
            onDuplicate={() => {
              add({ ...selected, id: crypto.randomUUID(), name: `${selected.name} (copy)` });
            }}
            onDelete={() => {
              remove(selected.id);
            }}
          />
        )}

        {view.kind === 'profile' && selected === undefined && (
          <p className="empty">No profile is selected. Pick one on the left or make a new one.</p>
        )}
      </main>
    </div>
  );
}

interface GuardStatusProps {
  backend: Backend;
  snapshot: Snapshot;
}

/** Shows whether the guard is on and lets the player switch it. */
function GuardStatus({ backend, snapshot }: GuardStatusProps) {
  const { armed, hotkeys, notice } = snapshot;
  const where = snapshot.gameFocused ? 'the game is in front' : 'waiting for the game window';

  return (
    <div className="guard">
      <button
        type="button"
        className={armed ? 'guard__switch guard__switch--on' : 'guard__switch'}
        aria-pressed={armed}
        onClick={() => {
          void backend.setArmed(!armed);
        }}
      >
        {armed ? 'Guarding' : 'Guard off'}
      </button>

      <span className="guard__detail">
        {notice?.type === 'profileUnusable' || !snapshot.profileUsable
          ? 'The profile in use is missing or has problems, so guarding cannot start.'
          : `${snapshot.profileName ?? 'No profile'} · ${armed ? where : `${hotkeys.toggle} switches it in the game`}`}
      </span>
    </div>
  );
}
