#!/usr/bin/env node
// In the real thing this is `npx sideband`. Here it finds the tools the
// desktop app already has, so nothing is downloaded.
import { existsSync, mkdirSync, symlinkSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url)), desktop = join(here, '../../apps/desktop/node_modules')
const link = (to, name) => { const at = join(here, 'node_modules', name); if (!existsSync(at)) { mkdirSync(dirname(at), { recursive: true }); symlinkSync(to, at, 'junction') } }
link(join(here, 'sdk'), 'sideband')
link(join(desktop, 'typescript'), 'typescript')
link(join(desktop, '.pnpm/esbuild@0.28.2/node_modules/esbuild'), 'esbuild')
process.env.SIDEBAND_POC_DIR ??= join(here, '.local')
process.env.SIDEBAND_POC_APPS_DIR ??= join(here, 'my-apps')
process.env.SIDEBAND_POC_CHECK ??= join(here, '../../target/debug', process.platform === 'win32' ? 'ss-apps-check.exe' : 'ss-apps-check')
process.env.SIDEBAND_POC_ROOM ??= join(here, '../../target/debug', process.platform === 'win32' ? 'ss-apps-room.exe' : 'ss-apps-room')
await import('./sdk/bin/sideband.mjs')
