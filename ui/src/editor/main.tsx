import '../styles/base.css';
import '../styles/advice.css';
import '../styles/editor.css';

import { mount } from '../shared/mount';

import { App } from './App';

mount(async (backend) => {
  const [db, config, snapshot] = await Promise.all([
    backend.getModDb(),
    backend.getConfig(),
    backend.getSnapshot(),
  ]);

  return <App backend={backend} db={db} initialConfig={config} initialSnapshot={snapshot} />;
});
