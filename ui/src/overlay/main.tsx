import '../styles/base.css';
import '../styles/advice.css';
import '../styles/overlay.css';

import type { Backend } from '../backend';
import type { Snapshot } from '../backend/types';
import { mount } from '../shared/mount';
import { useSnapshot } from '../shared/useSnapshot';

import { Overlay } from './Overlay';

function LiveOverlay({ backend, initial }: { backend: Backend; initial: Snapshot }) {
  return <Overlay snapshot={useSnapshot(backend, initial)} />;
}

mount(async (backend) => <LiveOverlay backend={backend} initial={await backend.getSnapshot()} />);
