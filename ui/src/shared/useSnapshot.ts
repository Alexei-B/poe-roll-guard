import { useEffect, useState } from 'react';

import type { Backend, Unsubscribe } from '../backend';
import type { Snapshot } from '../backend/types';

/** The state of the running session, kept up to date. */
export function useSnapshot(backend: Backend, initial: Snapshot): Snapshot {
  const [snapshot, setSnapshot] = useState(initial);

  useEffect(() => {
    const subscription = backend.onSnapshot(setSnapshot);

    // The session may have moved on between the first read and the
    // subscription taking effect.
    void subscription.then(() => backend.getSnapshot()).then(setSnapshot);

    return unsubscribeLater(subscription);
  }, [backend]);

  return snapshot;
}

/** An effect clean-up that ends a subscription once it has been set up. */
export function unsubscribeLater(subscription: Promise<Unsubscribe>): () => void {
  return () => {
    void subscription.then((unsubscribe) => {
      unsubscribe();
    });
  };
}
