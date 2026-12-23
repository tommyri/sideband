#!/usr/bin/env node
// PROOF OF CONCEPT. Builds and starts a private Sideband: its own server on
// this computer and two windows, Alex (you, the owner) and Noah (a member).
// Everything it makes is in .local/. Your real Sideband is never touched.
//   node run.mjs           start
//   node run.mjs --solo    only your window
//   node run.mjs --fresh   start with an empty server and new profiles (keeps my-apps/)
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, openSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createServer } from 'node:net'

const here = dirname(fileURLToPath(import.meta.url)), root = join(here, '../..'), desktop = join(root, 'apps/desktop'), local = join(here, '.local')
const exe = (name) => join(root, 'target/debug', process.platform === 'win32' ? `${name}.exe` : name)
const quoted = (p) => (p.includes(' ') ? `"${p}"` : p), cli = join(here, 'sideband.mjs')
const has = (flag) => process.argv.includes(flag), PORT = 57880
const step = (name, command, args, o = {}) => {
  process.stdout.write(`${name}… `)
  const from = Date.now(), r = spawnSync(command, args, { cwd: root, encoding: 'utf8', maxBuffer: 1e8, ...o })
  if (r.status !== 0) { console.log('failed\n'); console.error((r.stderr || r.stdout || String(r.error)).slice(-4000)); process.exit(1) }
  console.log(`${((Date.now() - from) / 1000).toFixed(0)} s`)
  return r.stdout
}
const free = await new Promise((ok) => { const s = createServer().once('error', () => ok(false)).listen(PORT, '127.0.0.1', () => s.close(() => ok(true))) })
if (!free) { console.error('It is already running. Close its windows, or stop it with Ctrl+C where you started it.'); process.exit(1) }

// Your author key stays, so apps you made are still yours.
if (has('--fresh')) for (const part of ['server', 'you', 'noah']) rmSync(join(local, part), { recursive: true, force: true })
if (!has('--no-build')) {
  if (!existsSync(join(desktop, 'node_modules'))) { console.error(`Run this first: pnpm --dir ${desktop} install`); process.exit(1) }
  if (!existsSync(join(here, '../krillion-prototype/node_modules'))) { console.error('Run this first: pnpm --dir experiments/krillion-prototype install (the screenshot reader comes from there)'); process.exit(1) }
  step('Building the pages', process.execPath, [join(desktop, 'node_modules/vite/bin/vite.js'), 'build'], { cwd: desktop, env: { ...process.env, VITE_SIDEBAND_APPS: here } })
  step('Building the server', 'cargo', ['build', '-p', 'ss-server', '-p', 'ss-apps', '--bins'])
  step('Building the desktop app (the first time takes a while)', 'cargo', ['build', '-p', 'socialspeak-desktop', '--features', 'tauri/custom-protocol'])
}

const data = join(local, 'server')
mkdirSync(local, { recursive: true })
if (!existsSync(join(data, 'config.toml'))) {
  mkdirSync(data, { recursive: true })
  const out = step('Making a server', exe('ss-server'), ['init', '--data-dir', data])
  const [, invite] = /owner invite: (\S+)/.exec(out) ?? [], [, fingerprint] = /fingerprint: (\S+)/.exec(out) ?? []
  mkdirSync(join(local, 'you'), { recursive: true })
  writeFileSync(join(local, 'you/join.json'), JSON.stringify({ host: '127.0.0.1', port: PORT, httpsPort: PORT, fingerprint, invite, name: 'Alex' }))
}

const children = new Set()
const start = (name, command, env) => {
  const log = openSync(join(local, `${name}.log`), 'w')
  const child = spawn(command[0], command.slice(1), { cwd: root, stdio: ['ignore', log, log], env: { ...process.env, SIDEBAND_POC_DIR: local, ...env } })
  children.add(child)
  child.on('exit', () => { children.delete(child); console.log(`${name} closed.`); if (name === 'server' || ![...children].some((c) => c.window)) stop() })
  return child
}
let stopping = false
function stop() { if (stopping) return; stopping = true; for (const c of children) c.kill('SIGTERM'); setTimeout(() => process.exit(), 400) }
process.on('SIGINT', stop); process.on('SIGTERM', stop); process.on('SIGHUP', stop)

start('server', [exe('ss-server'), 'run', '--data-dir', data], { SS_BIND_QUIC: `127.0.0.1:${PORT}`, SS_BIND_HTTP: `127.0.0.1:${PORT}`, SS_SERVER_NAME: 'App workshop', SS_LINK_PREVIEWS: 'false', SIDEBAND_POC_APPS: join(data, 'apps') })
await new Promise((r) => setTimeout(r, 700))
const window = (who, port) => { const c = start(who, [exe('socialspeak-desktop')], { SIDEBAND_POC_WHO: who, ...(has('--drive') && { SIDEBAND_POC_DRIVE: String(port) }) }); c.window = true }
window('you', 57881)
if (!has('--solo')) {
  // The first window invites the second one.
  for (let i = 0; i < 60 && !existsSync(join(local, 'noah')) && !stopping; i++) await new Promise((r) => setTimeout(r, 500))
  if (existsSync(join(local, 'noah'))) window('noah', 57882)
  else if (!stopping) console.log(`The second window has no invite yet. See ${join(local, 'you.log')}`)
}
console.log(`
Running. Make your first app in another terminal:

  node ${quoted(cli)} new my-app
  node ${quoted(cli)} dev my-app

Close both windows, or press Ctrl+C here, to stop everything.`)
