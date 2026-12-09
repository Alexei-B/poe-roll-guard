import { render, screen } from '@testing-library/react';

import { SAMPLE_ADVICE, sampleSnapshot } from '../backend/fixtures';

import { Overlay } from './Overlay';

describe('Overlay', () => {
  it('shows only how to switch the guard on while it is off', () => {
    render(<Overlay snapshot={sampleSnapshot('off')} />);

    expect(screen.getByText('Guard off')).toBeInTheDocument();
    expect(screen.getByText('F7 turns it on')).toBeInTheDocument();
    expect(screen.queryByText(/Hover an item/)).not.toBeInTheDocument();
  });

  it('asks for a check when no item has been checked', () => {
    render(<Overlay snapshot={sampleSnapshot('idle')} />);

    expect(screen.getByText('Guarding')).toBeInTheDocument();
    expect(screen.getByText('Minion physical jewel')).toBeInTheDocument();
    expect(screen.getByText('Hover an item and press Space to check it.')).toBeInTheDocument();
  });

  it('shows a full match as finished and locked', () => {
    render(<Overlay snapshot={sampleSnapshot('done')} />);

    expect(screen.getByText('Match. Stop rolling.')).toBeInTheDocument();
    expect(screen.getByText('Full match')).toBeInTheDocument();
    expect(screen.getAllByText('wanted')).toHaveLength(2);
    expect(screen.getByText(/Press Ctrl\+Space over it to unlock it/)).toBeInTheDocument();
    expect(screen.getByText('1 finished item is locked.')).toBeInTheDocument();
  });

  it('tells the player to augment a partial match with an open slot', () => {
    render(<Overlay snapshot={sampleSnapshot('augment')} />);

    expect(screen.getByText('Use an Orb of Augmentation')).toBeInTheDocument();
    expect(screen.getByText('Partial match')).toBeInTheDocument();
    expect(screen.getByText(/The open slot could roll/)).toBeInTheDocument();
    expect(
      screen.getByText('Clicks are blocked until you let go of Shift or pick up an orb.'),
    ).toBeInTheDocument();
  });

  it('says that clicks pass once the player has switched orbs', () => {
    render(<Overlay snapshot={{ ...sampleSnapshot('augment'), blocked: false }} />);

    expect(screen.getByText('Use an Orb of Augmentation')).toBeInTheDocument();
    expect(screen.getByText(/Clicks on this item pass: you are taken/)).toBeInTheDocument();
    expect(screen.queryByText(/blocked/)).not.toBeInTheDocument();
  });

  it('lets a failed roll through', () => {
    render(<Overlay snapshot={sampleSnapshot('reroll')} />);

    expect(screen.getByText('No match. Roll again.')).toBeInTheDocument();
    expect(screen.getByText('Clicks on this item pass.')).toBeInTheDocument();
  });

  it('explains why an unreadable item is locked', () => {
    render(<Overlay snapshot={sampleSnapshot('unreadable')} />);

    expect(screen.getByText('Could not read this item')).toBeInTheDocument();
    expect(screen.getByText(/not in the modifier database/)).toBeInTheDocument();
    expect(screen.queryByText(/match$/)).not.toBeInTheDocument();
  });

  it('warns, in place of "roll again", when the item level rules a match out', () => {
    render(
      <Overlay snapshot={{ ...sampleSnapshot('reroll'), advice: SAMPLE_ADVICE.outOfReach }} />,
    );

    expect(screen.getByText('This item can never match.')).toBeInTheDocument();
    expect(screen.getByText(/Its item level, 68, is too low/)).toBeInTheDocument();
    expect(screen.getByText('T2 or better needs item level 72')).toBeInTheDocument();
    expect(screen.queryByText(/Roll again/)).not.toBeInTheDocument();

    // The item is guarded like any other.
    expect(screen.getByText('Clicks on this item pass.')).toBeInTheDocument();
  });

  it('keeps the old verdict up, marked as such, while the item is read again', () => {
    render(
      <Overlay snapshot={{ ...sampleSnapshot('reroll'), lock: 'needsCheck', checking: true }} />,
    );

    expect(screen.getByText('No match. Roll again.')).toBeInTheDocument();
    expect(screen.getByText('Reading the item…')).toBeInTheDocument();
    expect(screen.queryByText(/Clicks are blocked/)).not.toBeInTheDocument();
    expect(screen.getByRole('main')).toHaveClass('overlay--reading');
  });

  it('says how to go on when a click left the item reading the same', () => {
    const snapshot = {
      ...sampleSnapshot('reroll'),
      lock: 'needsCheck',
      notice: { type: 'itemUnchanged' },
    } as const;

    render(<Overlay snapshot={snapshot} />);

    expect(
      screen.getByText(/still read the same after your click. Press Space/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/blocked until you check the item again \(Space\)/),
    ).toBeInTheDocument();
  });

  it('shows the latest notice', () => {
    const snapshot = { ...sampleSnapshot('idle'), notice: { type: 'nothingCopied' } as const };

    render(<Overlay snapshot={snapshot} />);

    expect(screen.getByText(/The game copied nothing/)).toBeInTheDocument();
  });

  it('flashes for each click blocked while it is open, not for earlier ones', () => {
    const snapshot = sampleSnapshot('done');
    const { rerender } = render(<Overlay snapshot={snapshot} />);

    expect(screen.queryByText('Click blocked')).not.toBeInTheDocument();

    rerender(<Overlay snapshot={{ ...snapshot, blockedClicks: snapshot.blockedClicks + 1 }} />);

    expect(screen.getByRole('status')).toHaveTextContent('Click blocked');
  });
});
