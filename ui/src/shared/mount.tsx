import { StrictMode } from 'react';
import type { ReactNode } from 'react';
import { createRoot } from 'react-dom/client';

import { connect } from '../backend';
import type { Backend } from '../backend';

import { messageOf } from './errors';

/**
 * Connects to the backend and shows what `load` builds from it in the page's
 * root element, or the reason it could not.
 */
export function mount(load: (backend: Backend) => Promise<ReactNode>): void {
  const container = document.getElementById('root');

  if (container === null) {
    throw new Error('The page has no root element.');
  }

  const root = createRoot(container);

  connect()
    .then(load)
    .then(
      (content) => {
        root.render(<StrictMode>{content}</StrictMode>);
      },
      (error: unknown) => {
        root.render(<p className="fatal">Roll Guard could not start: {messageOf(error)}</p>);
      },
    );
}
