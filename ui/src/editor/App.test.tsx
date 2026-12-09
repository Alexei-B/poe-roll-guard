import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';

import type { Backend } from '../backend';
import { SAMPLE_CONFIG, sampleSnapshot } from '../backend/fixtures';
import type { Config, Problem, Profile } from '../backend/types';
import { conditionsOf } from '../rules/tree';
import { MOD_DB, baseNamed, fakeBackend } from '../test-support';

import { App } from './App';

const ghastly = baseNamed('ghastly-eye-jewel');

/** Stands in for the backend's check: a magic item holds one prefix and one suffix. */
function problemsOf(profile: Profile): Problem[] {
  const count = (generation: string) =>
    conditionsOf(profile.rule).filter(
      (condition) =>
        ghastly.families.find((family) => family.id === condition.family)?.generation ===
        generation,
    ).length;

  return count('prefix') > 1 || count('suffix') > 1 ? [{ type: 'impossibleOnMagic' }] : [];
}

function setup(overrides: Partial<Backend> = {}) {
  const backend = fakeBackend('idle', overrides);
  const saveConfig = vi.spyOn(backend, 'saveConfig');

  render(
    <App
      backend={backend}
      db={MOD_DB}
      initialConfig={SAMPLE_CONFIG}
      initialSnapshot={sampleSnapshot('idle')}
    />,
  );

  return { user: userEvent.setup(), backend, saveConfig };
}

const saveButton = () => screen.getByRole('button', { name: 'Save' });

/** The fields that add a modifier to the sample rule's two groups. */
function addFields() {
  // The nested group comes before the field that adds to the group around it.
  const [toAnyGroup, toRoot] = screen.getAllByRole('combobox', { name: 'Add a modifier' });

  if (toAnyGroup === undefined || toRoot === undefined) {
    throw new Error('The sample rule should show two groups.');
  }

  return { toAnyGroup, toRoot };
}

describe('App', () => {
  it('shows the profile in use with its rule in one line', () => {
    setup();

    expect(screen.getByLabelText('Name')).toHaveValue('Minion physical jewel');
    expect(screen.getByLabelText('Base item')).toHaveValue('ghastly-eye-jewel');
    expect(screen.getByLabelText('The rule in one line')).toHaveTextContent(
      'Minions deal # to # additional Physical Damage [T1–2] AND (' +
        'Minions have #% increased Attack Speed / Minions have #% increased Cast Speed [T1] OR ' +
        'Minions Leech #% of Damage as Life [T1] OR ' +
        '+#% Chance to Block Attack Damage if you were Damaged by a Hit Recently [T1])',
    );
    expect(saveButton()).toBeDisabled();
  });

  it('saves an added modifier only when asked to', async () => {
    const { user, saveConfig } = setup();
    const { toAnyGroup } = addFields();

    await user.click(toAnyGroup);
    await user.keyboard('regenerate %{Enter}');

    expect(screen.getByText('Unsaved changes')).toBeInTheDocument();
    expect(saveConfig).not.toHaveBeenCalled();

    await user.click(saveButton());

    await waitFor(() => {
      expect(screen.queryByText('Unsaved changes')).not.toBeInTheDocument();
    });

    const [stored] = saveConfig.mock.calls[0] ?? [];
    const families = conditionsOf(stored?.profiles[0]?.rule ?? { type: 'all', rules: [] }).map(
      (condition) => condition.family,
    );

    expect(families).toEqual([
      'MinionAddedPhysicalDamage',
      'MinionAttackAndCastSpeed',
      'MinionLifeLeech',
      'ChanceToBlockIfDamagedRecently',
      'MinionLifeRegeneration',
    ]);
  });

  it('offers only modifiers that could be part of a match in that place', async () => {
    const validateProfiles: Backend['validateProfiles'] = (profiles) =>
      Promise.resolve(profiles.map(problemsOf));

    const { user } = setup({ validateProfiles });
    const { toAnyGroup, toRoot } = addFields();

    // The rule already asks for a prefix, so no second prefix can sit beside
    // it. An alternative to the wanted suffixes must itself be a suffix.
    await user.click(toAnyGroup);
    await screen.findByRole('button', { name: /cannot fit this rule/ });

    const offered = within(screen.getByRole('listbox')).getAllByRole('option');

    expect(offered.length).toBeGreaterThan(5);

    for (const option of offered) {
      expect(within(option).getByText('suffix')).toBeInTheDocument();
    }

    // The root group already holds a prefix and a suffix: nothing more fits.
    await user.click(toRoot);

    expect(
      await screen.findByText('The rest of the rule leaves no room for any of these.'),
    ).toBeInTheDocument();
    expect(within(screen.getByRole('listbox')).queryAllByRole('option')).toHaveLength(0);
  });

  it('lists what is wrong with the rule', async () => {
    const validateProfiles: Backend['validateProfiles'] = (profiles) =>
      Promise.resolve(profiles.map((): Problem[] => [{ type: 'emptyGroup' }]));

    setup({ validateProfiles });

    const problems = await screen.findByRole('list', { name: 'Problems with this rule' });

    expect(problems).toHaveTextContent('A group is empty.');
  });

  it('changes the accepted tier of a modifier', async () => {
    const { user } = setup();
    const tiers = screen.getByLabelText(
      'Accepted tiers of Minions deal # to # additional Physical Damage',
    );

    expect(tiers).toHaveValue('2');
    expect(screen.getByText('item level 72+')).toBeInTheDocument();

    await user.selectOptions(tiers, '1');

    expect(screen.getByLabelText('The rule in one line')).toHaveTextContent(
      /^Minions deal # to # additional Physical Damage \[T1\] AND/,
    );
    expect(screen.getByText('item level 83+')).toBeInTheDocument();
  });

  it('removes a modifier and discards the change again', async () => {
    const { user } = setup();

    await user.click(
      screen.getByRole('button', { name: 'Remove Minions Leech #% of Damage as Life' }),
    );

    expect(screen.getByLabelText('The rule in one line')).not.toHaveTextContent('Leech');

    await user.click(screen.getByRole('button', { name: 'Discard' }));

    expect(screen.getByLabelText('The rule in one line')).toHaveTextContent('Leech');
    expect(saveButton()).toBeDisabled();
  });

  it('adds, duplicates and deletes profiles', async () => {
    const { user } = setup();
    const side = within(screen.getByRole('navigation'));

    await user.click(side.getByRole('button', { name: 'New profile' }));

    expect(screen.getByLabelText('Name')).toHaveValue('New profile');
    expect(screen.getByLabelText('The rule in one line')).toHaveTextContent('(empty group)');

    await user.click(screen.getByRole('button', { name: 'Use this profile' }));

    expect(side.getByRole('button', { name: /New profile.*In use/ })).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Duplicate' }));

    expect(screen.getByLabelText('Name')).toHaveValue('New profile (copy)');

    // Deleting takes a second press.
    await user.click(screen.getByRole('button', { name: 'Delete' }));
    expect(screen.getByLabelText('Name')).toHaveValue('New profile (copy)');

    await user.click(screen.getByRole('button', { name: 'Really delete?' }));

    expect(side.queryByRole('button', { name: /copy/ })).not.toBeInTheDocument();
    expect(screen.getByLabelText('Name')).toHaveValue('New profile');
  });

  it('judges a pasted item against the rule as edited', async () => {
    const { user, backend } = setup();
    const evaluateItem = vi.spyOn(backend, 'evaluateItem');

    await user.click(screen.getByLabelText('Item text copied from the game'));
    await user.paste('Item Class: Abyss Jewels');

    expect(await screen.findByText('Use an Orb of Augmentation')).toBeInTheDocument();
    expect(screen.getByRole('list', { name: 'Conditions of the rule' })).toBeInTheDocument();
    expect(evaluateItem).toHaveBeenLastCalledWith(
      'Item Class: Abyss Jewels',
      SAMPLE_CONFIG.profiles[0],
    );
  });

  it('shows why pasted text could not be judged', async () => {
    const { user } = setup();

    await user.click(screen.getByLabelText('Item text copied from the game'));
    await user.paste('not an item');

    expect(await screen.findByRole('alert')).toHaveTextContent('does not look like an item');
  });

  it('switches the guard', async () => {
    const { user } = setup();

    await user.click(screen.getByRole('button', { name: 'Guarding' }));

    expect(await screen.findByRole('button', { name: 'Guard off' })).toHaveAttribute(
      'aria-pressed',
      'false',
    );
  });

  it('waits for a key when a hotkey is changed', async () => {
    const { user, backend } = setup();
    const beginHotkeyCapture = vi.spyOn(backend, 'beginHotkeyCapture');

    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await user.click(screen.getByRole('button', { name: /Change the key to: check/ }));

    expect(beginHotkeyCapture).toHaveBeenCalledExactlyOnceWith('check');
    expect(await screen.findByText('Press a key…')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Cancel' }));

    await waitFor(() => {
      expect(screen.queryByText('Press a key…')).not.toBeInTheDocument();
    });
  });

  it('edits how the item is read again after a click', async () => {
    const { user, saveConfig } = setup();

    await user.click(screen.getByRole('button', { name: 'Settings' }));

    const autoRescan = screen.getByRole('checkbox', {
      name: /Read the item again after each click/,
    });
    const requireCheck = screen.getByRole('checkbox', { name: /require a check after every roll/ });
    const wait = screen.getByLabelText('Wait before reading again (ms)');
    const retries = screen.getByLabelText('Further readings if the first tells nothing');

    expect(autoRescan).toBeChecked();
    expect(requireCheck).toBeDisabled();
    expect(wait).toHaveValue(150);
    expect(retries).toHaveValue(2);

    // A number can be typed digit by digit, and is pulled into range on leaving.
    await user.clear(wait);
    await user.type(wait, '5');
    expect(wait).toHaveValue(5);

    await user.tab();
    expect(wait).toHaveValue(30);

    await user.clear(wait);
    await user.type(wait, '250');
    await user.clear(retries);
    await user.type(retries, '0');
    await user.click(autoRescan);

    expect(requireCheck).toBeEnabled();

    await user.click(saveButton());

    await waitFor(() => {
      expect(saveConfig).toHaveBeenCalledOnce();
    });
    expect(saveConfig.mock.calls[0]?.[0].settings).toMatchObject({
      autoRescan: false,
      rescanDelayMs: 250,
      rescanRetries: 0,
      requireCheck: true,
    });
  });

  it('keeps unsaved edits when the backend binds a key', async () => {
    let announce: (config: Config) => void = () => undefined;

    const { user } = setup({
      onConfig: (listener) => {
        announce = listener;

        return Promise.resolve(() => undefined);
      },
    });

    await user.type(screen.getByLabelText('Name'), '!');

    const rebound = structuredClone(SAMPLE_CONFIG);
    rebound.settings.hotkeys.check.key = 'F2';
    announce(rebound);

    await waitFor(() => {
      expect(screen.getByLabelText('Name')).toHaveValue('Minion physical jewel!');
    });
    expect(screen.getByText('Unsaved changes')).toBeInTheDocument();

    // Discarding goes back to what the backend now has, new key included.
    await user.click(screen.getByRole('button', { name: 'Discard' }));

    expect(screen.getByLabelText('Name')).toHaveValue('Minion physical jewel');
    expect(saveButton()).toBeDisabled();
  });

  it('reports a failed save and keeps the edits', async () => {
    const { user } = setup({ saveConfig: () => Promise.reject(new Error('disk full')) });

    await user.type(screen.getByLabelText('Name'), '!');
    await user.click(saveButton());

    expect(await screen.findByRole('alert')).toHaveTextContent('Could not save: disk full');
    expect(screen.getByText('Unsaved changes')).toBeInTheDocument();
  });
});
