import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import { fileURLToPath, URL } from 'node:url';

// The native shell owns the final CSP; Vite serves only the development bundle.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, host: '127.0.0.1' },
  envPrefix: 'VITE_SYSTEM_DRIVE_',
  build: { target: 'es2022' },
  resolve: {
    // `file:../shared` supplies types to TypeScript, while this alias gives
    // Rollup the already-built ESM entry point during native-app bundling.
    alias: { '@system-drive/shared': fileURLToPath(new URL('../shared/dist/index.js', import.meta.url)) },
  },
});
