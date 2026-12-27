import { readFileSync } from 'node:fs'
import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { searchForWorkspaceRoot, type Connect, type Plugin } from 'vite'
import { defineConfig } from 'vitest/config'

// `pnpm build` runs once per window, so each window loads one script and one
// stylesheet with only its own code. A single build with several pages would
// share chunks and load `styles.css` before the feature styles it overrides.
const pages: Record<string, string> = { viewer: 'viewer.html', diagnostics: 'diagnostics.html' }

// Packaged builds get these headers from src-tauri/src/apps/page.rs. Without
// its policy the worker runs no app, so development needs the same ones.
const policies: Record<string, string> = {
  '/app-host.html': 'app-host-policy.txt',
  '/app-worker.js': 'app-worker-policy.txt',
}
const protectApps: Connect.NextHandleFunction = (request, response, next) => {
  const policy = policies[request.url?.split('?')[0] ?? '']
  if (policy)
    response.setHeader(
      'Content-Security-Policy',
      readFileSync(new URL(policy, import.meta.url), 'utf8').trim(),
    )
  next()
}
const appPolicies: Plugin = {
  name: 'app-policies',
  configureServer: (server) => void server.middlewares.use(protectApps),
  configurePreviewServer: (server) => void server.middlewares.use(protectApps),
}

export default defineConfig(({ mode }) => ({
  plugins: [react(), tailwindcss(), appPolicies],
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
  build: {
    rolldownOptions: { input: pages[mode] ?? 'index.html' },
    // The main window builds first and clears the output of the last build.
    emptyOutDir: !(mode in pages),
    copyPublicDir: !(mode in pages),
    // For WebKit on macOS and Linux. Permission bitsets require BigInt support.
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
}))
