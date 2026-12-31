// Local checks only. Nothing here dispatches Actions, signs or publishes.
import { execFileSync, spawnSync } from 'node:child_process'
import { readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { checkComposeVersion, desktopChanges } from './release-desktop.mjs'
import { crateVersion } from './release-gate.mjs'

const root = fileURLToPath(new URL('../', import.meta.url))
const desktop = fileURLToPath(new URL('../apps/desktop/', import.meta.url))

function revision() {
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' }).trim()
  return { sha: git('rev-parse', 'HEAD'), dirty: !!git('status', '--porcelain') }
}

async function releaseInputs() {
  const read = file => readFile(new URL('../' + file, import.meta.url), 'utf8')
  const version = crateVersion(await read('Cargo.toml'), await read('crates/ss-server/Cargo.toml'))
  if (!version.includes('-alpha.')) throw new Error('Expected an alpha version in ss-server')
  await desktopChanges(version)
  await checkComposeVersion(version)
  console.log('Release notes for ' + version)
}

function run(command, args) {
  const frontend = command === 'pnpm'
  const result = spawnSync(command, args, {
    cwd: frontend ? desktop : root,
    stdio: 'inherit',
    env: frontend ? { ...process.env, CI: 'true' } : process.env,
    shell: frontend && process.platform === 'win32',
  })
  if (result.signal) process.exit(1)
  if (result.error) throw result.error
  if (result.status !== 0) throw new Error('exit ' + result.status)
}

// Keep independent checks running. Only pnpm needs a validated toolchain
// and frozen install. In particular a lint error must not hide a failed test.
export async function checkAlpha({ execute = run, inputs = releaseInputs, head = revision } = {}) {
  const start = head()
  console.log('Checking ' + start.sha + (start.dirty ? ' with local changes' : ''))
  const failures = []
  async function check(label, task) {
    console.log('\n→ ' + label)
    try {
      await task()
      return true
    } catch (error) {
      console.error(label + ' failed (' + error.message + ')')
      failures.push(label)
      return false
    }
  }
  const step = (cmd, ...args) => check([cmd, ...args].join(' '), () => execute(cmd, args))

  await check('Alpha version and notes', inputs)
  await step('python3', 'scripts/check-public-repo.test.py')
  await step('python3', 'scripts/check-public-repo.py')
  await step('just', 'fmt-check')
  await step('cargo', 'clippy', '--locked', '--workspace', '--all-targets', '--keep-going', '--', '-D', 'warnings')
  await step('cargo', 'test', '--locked', '-p', 'ss-server', '--test', 'authorization_audit')
  await step('just', 'plan-check')
  await step('just', 'check-deps')
  await step('node', '--test', 'scripts/build-test-desktop.test.mjs', 'scripts/release-desktop.test.mjs',
    'scripts/release-gate.test.mjs', 'scripts/check-desktop-toolchain.test.mjs', 'scripts/check-alpha.test.mjs')
  if (await step('node', 'scripts/check-desktop-toolchain.mjs') &&
      await step('pnpm', 'install', '--frozen-lockfile')) {
    await step('pnpm', 'check')
    await step('pnpm', 'run', 'test:compact')
  }
  await step('cargo', 'test', '--locked', '--workspace', '--no-fail-fast')
  await step('cargo', 'deny', '--locked', 'check')

  const end = head()
  if (start.sha !== end.sha || (!start.dirty && end.dirty)) failures.push('Checkout changed during validation')
  if (failures.length) throw new Error('Failed checks\n  ' + failures.join('\n  '))
  console.log(start.dirty
    ? 'Local checks passed with uncommitted changes. Recheck the clean release commit.'
    : 'Local alpha checks passed for ' + start.sha)
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  await checkAlpha().catch(error => {
    console.error(error.message)
    process.exitCode = 1
  })
}
