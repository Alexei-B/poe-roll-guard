import { useState } from 'react';

import type { Backend } from '../backend';
import type { HotkeyAction, Settings, Snapshot } from '../backend/types';
import { actionText, noticeText } from '../shared/messages';

interface SettingsPanelProps {
  backend: Backend;
  /** The settings as they are being edited. */
  settings: Settings;
  snapshot: Snapshot;
  onChange: (settings: Settings) => void;
}

const ACTIONS: readonly HotkeyAction[] = ['check', 'unlock', 'toggle'];

/** Edits the key bindings and the behaviour of the guard. */
export function SettingsPanel({ backend, settings, snapshot, onChange }: SettingsPanelProps) {
  const { notice } = snapshot;

  return (
    <div className="profile">
      <section className="panel" aria-labelledby="keys-heading">
        <h2 id="keys-heading">Keys</h2>
        <p className="hint">
          A new key takes effect, and is saved, as soon as you press it. The check key is only taken
          from the game while guarding is on, and works with Shift held too.
        </p>

        <ul className="keys">
          {ACTIONS.map((action) => (
            <HotkeyRow key={action} backend={backend} action={action} snapshot={snapshot} />
          ))}
        </ul>

        {notice?.type === 'hotkeyInUse' && (
          <p className="problem" role="alert">
            {noticeText(notice, snapshot.hotkeys)}
          </p>
        )}
      </section>

      <section className="panel" aria-labelledby="guard-heading">
        <h2 id="guard-heading">Guard</h2>

        <label className="check">
          <input
            type="checkbox"
            checked={settings.autoRescan}
            onChange={(event) => {
              onChange({ ...settings, autoRescan: event.target.checked });
            }}
          />
          <span>
            Read the item again after each click
            <span className="hint">
              When you let go of the mouse button after a click on an item you have checked, the
              item is copied again and judged, so the check key is only needed for the first look at
              an item. Further clicks on the item are dropped until the new reading is in, and stay
              blocked if it is a match, needs an augment, or could not be read.
            </span>
          </span>
        </label>

        <div className="fields">
          <NumberField
            label="Wait before reading again (ms)"
            min={30}
            max={2000}
            value={settings.rescanDelayMs}
            onChange={(rescanDelayMs) => {
              onChange({ ...settings, rescanDelayMs });
            }}
          />

          <NumberField
            label="Further readings if the first tells nothing"
            min={0}
            max={5}
            value={settings.rescanRetries}
            onChange={(rescanRetries) => {
              onChange({ ...settings, rescanRetries });
            }}
          />
        </div>

        <p className="hint">
          The game needs a moment to apply a click. Reading too early finds the item as it was, or
          finds nothing. The item is then read again after the same wait, as often as set here, and
          only after that is it blocked until you press the check key. Each reading sends the copy
          shortcut once: with 0, exactly one copy follows each click. Raise the wait if rolls are
          often read twice; lower it to roll faster.
        </p>

        <label className="check">
          <input
            type="checkbox"
            checked={settings.requireCheck}
            disabled={settings.autoRescan}
            onChange={(event) => {
              onChange({ ...settings, requireCheck: event.target.checked });
            }}
          />
          <span>
            Otherwise, require a check after every roll
            <span className="hint">
              Only matters while reading again is off. After each click on a checked item, further
              clicks on it are blocked until you check it yourself. Without either, only items
              judged finished or in need of an augment are blocked, and clicking fast can roll over
              a match.
            </span>
          </span>
        </label>

        <div className="fields">
          <label className="field">
            <span>Game window title</span>
            <input
              type="text"
              value={settings.gameWindowTitle}
              onChange={(event) => {
                onChange({ ...settings, gameWindowTitle: event.target.value });
              }}
            />
          </label>

          <NumberField
            label="Item size (‰ of game height)"
            min={10}
            max={100}
            value={settings.guardRadiusPermille}
            onChange={(guardRadiusPermille) => {
              onChange({ ...settings, guardRadiusPermille });
            }}
          />

          <NumberField
            label="Largest item slot (‰ of game height)"
            min={50}
            max={400}
            value={settings.itemReachPermille}
            onChange={(itemReachPermille) => {
              onChange({ ...settings, itemReachPermille });
            }}
          />

          <NumberField
            label="Orb size (‰ of game height)"
            min={5}
            max={60}
            value={settings.orbRadiusPermille}
            onChange={(orbRadiusPermille) => {
              onChange({ ...settings, orbRadiusPermille });
            }}
          />
        </div>

        <p className="hint">
          Keys and clicks are only looked at while a window with exactly this title is in front. The
          item and orb sizes say how far from the spot where it was read the cursor still counts as
          being on the same item or orb. An item can be larger than that, the crafting slot of the
          currency tab for one: a click within the largest item slot of a guarded item, on a spot
          that has not been read, is held back and the spot is read first.
        </p>
      </section>

      <section className="panel" aria-labelledby="overlay-heading">
        <h2 id="overlay-heading">Overlay position</h2>

        <div className="fields">
          <NumberField
            label="Centre, % from the left"
            min={0}
            max={100}
            value={settings.overlay.xPercent}
            onChange={(xPercent) => {
              onChange({ ...settings, overlay: { ...settings.overlay, xPercent } });
            }}
          />

          <NumberField
            label="Top edge, % from the top"
            min={0}
            max={100}
            value={settings.overlay.yPercent}
            onChange={(yPercent) => {
              onChange({ ...settings, overlay: { ...settings.overlay, yPercent } });
            }}
          />
        </div>

        <p className="hint">
          The overlay can only appear over the game in windowed or borderless mode.
        </p>
      </section>
    </div>
  );
}

interface HotkeyRowProps {
  backend: Backend;
  action: HotkeyAction;
  snapshot: Snapshot;
}

function HotkeyRow({ backend, action, snapshot }: HotkeyRowProps) {
  const capturing = snapshot.capturing === action;

  return (
    <li className="keys__row">
      <span className="keys__action">{actionText(action)}</span>
      <kbd className="keys__key">{capturing ? 'Press a key…' : snapshot.hotkeys[action]}</kbd>

      {capturing ? (
        <button
          type="button"
          onClick={() => {
            void backend.cancelHotkeyCapture();
          }}
        >
          Cancel
        </button>
      ) : (
        <button
          type="button"
          aria-label={`Change the key to: ${actionText(action).toLowerCase()}`}
          onClick={() => {
            void backend.beginHotkeyCapture(action);
          }}
        >
          Change
        </button>
      )}
    </li>
  );
}

interface NumberFieldProps {
  label: string;
  min: number;
  max: number;
  value: number;
  onChange: (value: number) => void;
}

/**
 * A whole number kept between `min` and `max`.
 *
 * What is typed is left alone until the field is left, so that a number can
 * be typed digit by digit. Numbers within the range take effect at once; on
 * leaving the field, anything else is replaced by the nearest allowed value.
 */
function NumberField({ label, min, max, value, onChange }: NumberFieldProps) {
  const [typed, setTyped] = useState<string | null>(null);

  return (
    <label className="field field--number">
      <span>{label}</span>
      <input
        type="number"
        min={min}
        max={max}
        step={1}
        value={typed ?? value}
        onChange={(event) => {
          const entered = Math.round(event.target.valueAsNumber);

          setTyped(event.target.value);

          if (entered >= min && entered <= max) {
            onChange(entered);
          }
        }}
        onBlur={(event) => {
          const entered = Math.round(event.target.valueAsNumber);

          setTyped(null);

          if (Number.isFinite(entered)) {
            onChange(Math.min(Math.max(entered, min), max));
          }
        }}
      />
    </label>
  );
}
