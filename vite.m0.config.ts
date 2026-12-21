import { resolve } from 'node:path';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

// Standalone M0-002 build config for the APIX main application only.
// It intentionally does not include the concurrently owned design-demos entry in vite.config.ts
// and does not depend on prototype files existing under src/design-*.
export default defineConfig({
  root: __dirname,
  plugins: [react()],
  build: {
    outDir: 'dist-m0',
    emptyOutDir: true,
    rollupOptions: {
      input: {
        main: resolve(__dirname, 'index.html'),
      },
    },
  },
});
