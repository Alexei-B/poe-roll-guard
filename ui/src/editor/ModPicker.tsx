import { useEffect, useId, useState } from 'react';
import type { KeyboardEvent } from 'react';

import type { Family } from '../backend/types';
import { searchFamilies, tierValues } from '../rules/families';

interface ModPickerProps {
  /** Every modifier that can roll on the base item. */
  families: readonly Family[];
  /** The modifier currently chosen, shown while the picker is closed. */
  value: Family | null;
  /** The accessible name of the field. */
  label: string;
  placeholder: string;
  onPick: (family: Family) => void;
  /**
   * Resolves with the identifiers of the modifiers that could never be part
   * of a match in this picker's place. Asked each time the list opens.
   */
  findUnfit: () => Promise<ReadonlySet<string>>;
}

const NONE: ReadonlySet<string> = new Set();

/**
 * A text field that lists the modifiers of the base item as the player types.
 *
 * Modifiers that cannot fit the rule are left out of the list, with a line at
 * its end saying how many and a way to show them anyway.
 */
export function ModPicker({
  families,
  value,
  label,
  placeholder,
  onPick,
  findUnfit,
}: ModPickerProps) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);
  const [unfit, setUnfit] = useState(NONE);
  const [showUnfit, setShowUnfit] = useState(false);

  const matches = searchFamilies(families, query);
  const hidden = matches.filter((family) => unfit.has(family.id)).length;
  const options = showUnfit ? matches : matches.filter((family) => !unfit.has(family.id));
  const activeOption = options[Math.min(active, options.length - 1)];
  const optionId = (family: Family) => `${id}-${family.id}`;

  useEffect(() => {
    if (open && activeOption !== undefined) {
      document.getElementById(`${id}-${activeOption.id}`)?.scrollIntoView({ block: 'nearest' });
    }
  }, [open, activeOption, id]);

  const show = () => {
    setOpen(true);
    setQuery('');
    setActive(0);
    setShowUnfit(false);

    void findUnfit().then(setUnfit, () => {
      // Without an answer every modifier is offered, which is the safe side.
      setUnfit(NONE);
    });
  };

  const pick = (family: Family) => {
    setOpen(false);
    onPick(family);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (!open) {
      if (event.key === 'ArrowDown') {
        event.preventDefault();
        show();
      }

      return;
    }

    switch (event.key) {
      case 'ArrowDown':
        event.preventDefault();
        setActive(Math.min(active + 1, options.length - 1));
        break;
      case 'ArrowUp':
        event.preventDefault();
        setActive(Math.max(active - 1, 0));
        break;
      case 'Enter':
        event.preventDefault();

        if (activeOption !== undefined) {
          pick(activeOption);
        }

        break;
      case 'Escape':
        event.preventDefault();
        setOpen(false);
        break;
    }
  };

  return (
    <div className="picker">
      <input
        className="picker__input"
        type="text"
        role="combobox"
        aria-label={label}
        aria-expanded={open}
        aria-controls={`${id}-list`}
        aria-autocomplete="list"
        aria-activedescendant={open && activeOption ? optionId(activeOption) : undefined}
        autoComplete="off"
        spellCheck={false}
        placeholder={placeholder}
        value={open ? query : (value?.label ?? '')}
        onFocus={show}
        onClick={() => {
          if (!open) {
            show();
          }
        }}
        onBlur={() => {
          setOpen(false);
        }}
        onChange={(event) => {
          setOpen(true);
          setQuery(event.target.value);
          setActive(0);
        }}
        onKeyDown={onKeyDown}
      />

      {open && (
        // Pressing the mouse inside the list must not take the focus away from
        // the field, or the list would close before the click lands.
        <div
          className="picker__popup"
          onMouseDown={(event) => {
            event.preventDefault();
          }}
        >
          <ul className="picker__list" id={`${id}-list`} role="listbox" aria-label={label}>
            {options.map((family) => (
              <Option
                key={family.id}
                id={optionId(family)}
                family={family}
                active={family === activeOption}
                unfit={unfit.has(family.id)}
                onPick={pick}
              />
            ))}
          </ul>

          {options.length === 0 && (
            <p className="picker__empty">
              {hidden > 0
                ? 'The rest of the rule leaves no room for any of these.'
                : 'No modifier of this base item matches.'}
            </p>
          )}

          {hidden > 0 && (
            <button
              type="button"
              className="picker__more"
              tabIndex={-1}
              onClick={() => {
                setShowUnfit(!showUnfit);
              }}
            >
              {showUnfit ? 'Hide' : 'Show'} {hidden} that cannot fit this rule on a magic item
            </button>
          )}
        </div>
      )}
    </div>
  );
}

interface OptionProps {
  id: string;
  family: Family;
  active: boolean;
  unfit: boolean;
  onPick: (family: Family) => void;
}

function Option({ id, family, active, unfit, onPick }: OptionProps) {
  const best = family.tiers[0];
  const tiers = family.tiers.length === 1 ? '1 tier' : `${String(family.tiers.length)} tiers`;

  return (
    <li
      id={id}
      role="option"
      aria-selected={active}
      className={unfit ? 'option option--unfit' : 'option'}
      onClick={() => {
        onPick(family);
      }}
    >
      <span className={`badge badge--${family.generation}`}>{family.generation}</span>
      <span className="option__label">{family.label}</span>
      <span className="option__detail">
        {tiers}
        {best !== undefined && `, best: ${tierValues(best)}`}
        {unfit && ' · cannot fit this rule'}
      </span>
    </li>
  );
}
