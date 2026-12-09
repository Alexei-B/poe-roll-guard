import { resolve } from 'node:path';

import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

// The app has two windows, each with its own HTML entry point.
export default defineConfig({
  root: 'ui',
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    fs: { allow: ['..'] },
  },
  build: {
    outDir: '../dist',
    emptyOutDir: true,
    target: 'es2023',
    rolldownOptions: {
      input: {
        editor: resolve(import.meta.dirname, 'ui/index.html'),
        overlay: resolve(import.meta.dirname, 'ui/overlay.html'),
      },
    },
  },
});
