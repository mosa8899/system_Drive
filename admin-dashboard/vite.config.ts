import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import { fileURLToPath, URL } from 'node:url';

// Vite serves the dashboard bundle; the Tauri shell owns the final CSP.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1421,
    strictPort: true,
    host: '127.0.0.1',
    // Cargo rewrites locked executables under this tree while Tauri compiles.
    // Keeping it out of Vite's watcher avoids Windows EBUSY watcher failures.
    watch: { ignored: ['**/src-tauri/target/**'] },
  },
  envPrefix: 'VITE_SYSTEM_DRIVE_',
  build: { target: 'es2022' },
  resolve: {
    alias: { '@system-drive/shared': fileURLToPath(new URL('../shared/dist/index.js', import.meta.url)) },
  },
});
