import { useState } from 'react';

import type { Snapshot } from '../backend/types';
import { AdviceView } from '../shared/AdviceView';
import { augmentLockText, lockText, noticeText } from '../shared/messages';

/**
 * What the player sees on top of the game. It only displays: the window is
 * click-through, so nothing in it can be interacted with.
 */
export function Overlay({ snapshot }: { snapshot: Snapshot }) {
  const { hotkeys, notice } = snapshot;

  return (
    <main className={snapshot.checking ? 'overlay overlay--reading' : 'overlay'}>
      <header className={snapshot.armed ? 'bar bar--armed' : 'bar'}>
        <span className="bar__state">{snapshot.armed ? 'Guarding' : 'Guard off'}</span>
        <span className="bar__detail">
          {snapshot.armed
            ? (snapshot.profileName ?? 'No profile')
            : `${hotkeys.toggle} turns it on`}
        </span>
      </header>

      {snapshot.armed && <Body snapshot={snapshot} />}

      {notice !== null && <p className="overlay__notice">{noticeText(notice, hotkeys)}</p>}

      <BlockedFlash count={snapshot.blockedClicks} />
    </main>
  );
}

function Body({ snapshot }: { snapshot: Snapshot }) {
  const { advice, hotkeys, lock } = snapshot;

  if (advice === null && snapshot.checking) {
    return <p className="overlay__hint">Reading the item…</p>;
  }

  if (advice === null) {
    return (
      <p className="overlay__hint">
        Hover an item and press {hotkeys.check} to check it.
        <Finished count={snapshot.finishedItems} />
      </p>
    );
  }

  const { blocked } = snapshot;

  return (
    <>
      <AdviceView advice={advice} detail="compact" />

      {/* While the item is read again after a click, the verdict on screen is the old one. */}
      {snapshot.checking && <p className="overlay__lock">Reading the item…</p>}

      {!snapshot.checking && lock !== null && (
        <p className={blocked ? 'overlay__lock overlay__lock--blocked' : 'overlay__lock'}>
          {lock === 'useAugment'
            ? augmentLockText(blocked, snapshot.hand)
            : lockText(lock, hotkeys)}
        </p>
      )}

      <Finished count={snapshot.finishedItems} />
    </>
  );
}

function Finished({ count }: { count: number }) {
  if (count === 0) {
    return null;
  }

  return (
    <span className="overlay__finished">
      {count === 1 ? ' 1 finished item is locked.' : ` ${String(count)} finished items are locked.`}
    </span>
  );
}

/**
 * Flashes each time a click is blocked. The count is the element's key, so
 * every new block starts the animation afresh.
 */
function BlockedFlash({ count }: { count: number }) {
  // Blocks from before the overlay opened are not news.
  const [countAtStart] = useState(count);

  if (count === countAtStart) {
    return null;
  }

  return (
    <p key={count} className="overlay__flash" role="status">
      Click blocked
    </p>
  );
}
