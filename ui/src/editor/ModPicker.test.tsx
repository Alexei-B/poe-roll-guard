import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';

import type { Family } from '../backend/types';
import { baseNamed } from '../test-support';

import { ModPicker } from './ModPicker';

const { families } = baseNamed('ghastly-eye-jewel');
const prefixes = families.filter((family) => family.generation === 'prefix');

function setup(unfit: readonly Family[] = [], value: Family | null = null) {
  const onPick = vi.fn<(family: Family) => void>();
  const findUnfit = vi.fn(() => Promise.resolve(new Set(unfit.map((family) => family.id))));

  render(
    <ModPicker
      families={families}
      value={value}
      label="Modifier"
      placeholder="Pick a modifier"
      onPick={onPick}
      findUnfit={findUnfit}
    />,
  );

  return { user: userEvent.setup(), field: screen.getByRole('combobox'), onPick, findUnfit };
}

describe('ModPicker', () => {
  it('lists every modifier of the base item when it opens', async () => {
    const { user, field } = setup();

    expect(screen.queryByRole('listbox')).not.toBeInTheDocument();

    await user.click(field);

    expect(await screen.findAllByRole('option')).toHaveLength(families.length);
    expect(field).toHaveAttribute('aria-expanded', 'true');
  });

  it('narrows the list as the player types and picks with Enter', async () => {
    const { user, field, onPick } = setup();

    await user.click(field);
    await user.keyboard('minion phys');

    const options = screen.getAllByRole('option');

    expect(options).toHaveLength(1);
    expect(options[0]).toHaveTextContent('Minions deal # to # additional Physical Damage');
    expect(options[0]).toHaveTextContent('6 tiers, best: (23-26), (33-39)');

    await user.keyboard('{Enter}');

    expect(onPick).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ id: 'MinionAddedPhysicalDamage' }),
    );
    expect(screen.queryByRole('listbox')).not.toBeInTheDocument();
  });

  it('moves through the list with the arrow keys', async () => {
    const { user, field, onPick } = setup();

    await user.click(field);
    await user.keyboard('{ArrowDown}{ArrowDown}{ArrowUp}');

    expect(screen.getAllByRole('option')[1]).toHaveAttribute('aria-selected', 'true');

    await user.keyboard('{Enter}');

    expect(onPick).toHaveBeenCalledExactlyOnceWith(families[1]);
  });

  it('picks the modifier that is clicked', async () => {
    const { user, field, onPick } = setup();

    await user.click(field);
    await user.click(screen.getByRole('option', { name: /Minions Leech/ }));

    expect(onPick).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ id: 'MinionLifeLeech' }),
    );
  });

  it('says so when nothing matches', async () => {
    const { user, field } = setup();

    await user.click(field);
    await user.keyboard('zzz');

    expect(screen.queryAllByRole('option')).toHaveLength(0);
    expect(screen.getByText('No modifier of this base item matches.')).toBeInTheDocument();
  });

  it('leaves out modifiers that cannot fit, until asked to show them', async () => {
    const { user, field, findUnfit } = setup(prefixes);
    const fitting = families.length - prefixes.length;

    await user.click(field);

    const more = await screen.findByRole('button', { name: /cannot fit this rule/ });

    expect(findUnfit).toHaveBeenCalledOnce();
    expect(more).toHaveTextContent(`Show ${String(prefixes.length)} that cannot fit`);
    expect(screen.getAllByRole('option')).toHaveLength(fitting);

    await user.click(more);

    expect(screen.getAllByRole('option')).toHaveLength(families.length);
    expect(field).toHaveFocus();
  });

  it('shows the chosen modifier while closed and forgets a search on Escape', async () => {
    const chosen = families.find((family) => family.id === 'MinionLifeLeech') ?? null;
    const { user, field, onPick } = setup([], chosen);

    expect(field).toHaveValue(chosen?.label);

    await user.click(field);
    await user.keyboard('block{Escape}');

    expect(screen.queryByRole('listbox')).not.toBeInTheDocument();
    expect(field).toHaveValue(chosen?.label);
    expect(onPick).not.toHaveBeenCalled();
  });
});
