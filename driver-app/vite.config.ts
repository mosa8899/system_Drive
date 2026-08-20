import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import { fileURLToPath, URL } from 'node:url';

// Tauri owns the production CSP; Vite hosts only the local development bundle.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1421, strictPort: true, host: '127.0.0.1' },
  envPrefix: 'VITE_SYSTEM_DRIVE_',
  build: { target: 'es2022' },
  resolve: {
    // The desktop bundle consumes the current local shared ESM output.
    alias: { '@system-drive/shared': fileURLToPath(new URL('../shared/dist/index.js', import.meta.url)) },
  },
});
