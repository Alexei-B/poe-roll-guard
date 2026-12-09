import '@testing-library/jest-dom/vitest';

import { cleanup } from '@testing-library/react';

// jsdom has no layout, so it does not implement scrolling an element into view.
Element.prototype.scrollIntoView = () => undefined;

afterEach(() => {
  cleanup();
});
