import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [react()],
  test: {
    globals: true,
    environment: 'jsdom',
    include: ['ui/src/**/*.test.{ts,tsx}', 'scripts/**/*.test.ts'],
    setupFiles: ['ui/src/test-setup.ts'],
    restoreMocks: true,
  },
});
