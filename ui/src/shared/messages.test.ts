import { augmentLockText, lockText, noticeText, problemText } from './messages';

const HOTKEYS = { check: 'Space', unlock: 'Ctrl+Space', toggle: 'F7' };

describe('lockText', () => {
  it('names the key that lifts the lock', () => {
    expect(lockText('needsCheck', HOTKEYS)).toContain('(Space)');
    expect(lockText('done', HOTKEYS)).toContain('Ctrl+Space');
    expect(lockText('unreadable', HOTKEYS)).toContain('Ctrl+Space');
  });
});

describe('augmentLockText', () => {
  it('says what opens an item that should be augmented', () => {
    expect(augmentLockText(true, { state: 'empty' })).toBe(
      'Clicks are blocked until you let go of Shift or pick up an orb.',
    );
  });

  it('says that an orb it could not recognise is taken for the right one', () => {
    expect(augmentLockText(false, { state: 'unknown' })).toContain(
      'taken to have switched to an Orb of Augmentation',
    );
  });

  it('names an orb it recognised, whether that opens the item or not', () => {
    expect(augmentLockText(true, { state: 'holding', orb: 'alteration' })).toBe(
      'Clicks are blocked: you picked up an Orb of Alteration.',
    );

    expect(augmentLockText(false, { state: 'holding', orb: 'augmentation' })).toBe(
      'Clicks on this item pass: you picked up an Orb of Augmentation.',
    );
  });
});

describe('noticeText', () => {
  it('says which action already has the key', () => {
    const text = noticeText({ type: 'hotkeyInUse', action: 'toggle' }, HOTKEYS);

    expect(text).toContain('turn guarding on or off');
    expect(text).toContain('F7');
  });
});

describe('problemText', () => {
  const labelOf = (family: string) => `<${family}>`;

  it('uses the display name of the modifier', () => {
    const problem = { type: 'tierOutOfRange', family: 'Phys', worstTier: 7, tiers: 5 } as const;

    expect(problemText(problem, labelOf)).toBe('<Phys> has 5 tiers, so tier 7 does not exist.');
  });

  it('explains what a magic item cannot hold', () => {
    expect(problemText({ type: 'impossibleOnMagic' }, labelOf)).toContain(
      'one prefix and one suffix',
    );
  });
});
