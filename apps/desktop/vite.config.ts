import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { searchForWorkspaceRoot } from 'vite'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: '127.0.0.1',
    // The onboarding test reads the server's default port from the Rust source;
    // the built-in emoji catalog and release history live outside the app.
    fs: {
      allow: [
        searchForWorkspaceRoot(process.cwd()),
        '../../crates/ss-net/src',
        '../../crates/ss-core/data',
        '../../docs/releases',
      ],
    },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  assetsInclude: ['**/*.onnx'],
  worker: { format: 'es' },
  build: {
    // macOS 13 ships Safari 16; permission bitsets require BigInt support.
    target: process.env.TAURI_ENV_PLATFORM === 'windows' ? 'chrome105' : 'safari16',
    minify: process.env.TAURI_ENV_DEBUG ? false : 'oxc',
    sourcemap: Boolean(process.env.TAURI_ENV_DEBUG),
  },
  test: {
    environment: 'jsdom',
    // Stylesheets stay empty in tests, except as text (`?raw`) for tests
    // that read their selectors.
    css: { include: [/\.css\?raw$/] },
  },
})
