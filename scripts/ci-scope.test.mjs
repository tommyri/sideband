import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtemp, readdir, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test from 'node:test'
import { split } from '../apps/desktop/e2e/shard.mjs'
import { changedFiles, checks, skippedChecks } from './ci-scope.mjs'

const all = Object.keys(checks)
const read = file => readFile(new URL('../' + file, import.meta.url), 'utf8')

test('changes outside the Rust crates skip every extra check', () => {
  assert.deepEqual(skippedChecks(['apps/desktop/src/App.tsx', 'apps/desktop/pnpm-lock.yaml', 'docs/security.md', 'README.md']), all)
})

test('dependencies, toolchain, workflows and unknown paths run everything', () => {
  for (const file of ['Cargo.lock', 'Cargo.toml', 'crates/ss-video/Cargo.toml', 'apps/desktop/src-tauri/Cargo.toml', 'fuzz/Cargo.lock',
    'rust-toolchain.toml', '.cargo/config.toml', '.github/workflows/ci.yml', '.github/actions/check-media/action.yml',
    'scripts/ci-scope.mjs', 'scripts/install-linux-deps.sh', '.dockerignore', 'crates/ss-core/src/lib.rs', 'crates/new/src/lib.rs', 'docs-old/x']) {
    assert.deepEqual(skippedChecks(['docs/security.md', file]), [], file)
  }
  assert.deepEqual(skippedChecks([]), [])
})

test('one crate skips only the checks that do not use it', () => {
  assert.deepEqual(skippedChecks(['crates/ss-server/src/main.rs']), ['media'])
  assert.deepEqual(skippedChecks(['crates/ss-video/src/lib.rs']), ['sessions', 'chaos', 'smoke'])
  assert.deepEqual(skippedChecks(['deploy/smoke.sh']), ['media', 'sessions', 'chaos'])
  assert.deepEqual(skippedChecks(['crates/ss-video/src/lib.rs', 'crates/ss-server/src/main.rs']), [])
})

test('no check skips a crate that it builds', async () => {
  const names = await readdir(new URL('../crates/', import.meta.url))
  const manifests = Object.fromEntries(await Promise.all(names.map(async name => [name, await read(`crates/${name}/Cargo.toml`)])))
  for (const [check, { crates, unaffectedBy }] of Object.entries(checks)) {
    const built = new Set()
    const visit = (name, root) => {
      if (built.has(name)) return
      built.add(name)
      // Cargo ignores a dependency's own test dependencies.
      const sections = manifests[name].split(/^(?=\[)/m).filter(section =>
        /^\[(target\..+\.)?(build-)?dependencies\]/.test(section) || (root && /^\[(target\..+\.)?dev-dependencies\]/.test(section)))
      for (const [line, crate] of sections.join('\n').matchAll(/^(ss-[\w-]+).*$/gm)) {
        if (!line.includes('optional = true')) visit(crate, false)
      }
    }
    crates.forEach(name => visit(name, true))
    assert(built.has('ss-core') && built.has('ss-client-core'), check)
    for (const name of built) assert(!unaffectedBy.includes(`crates/${name}/`), `${check} builds ${name}`)
  }
})

test('changed files start at the merge base and include both ends of a move', async t => {
  const cwd = await mkdtemp(path.join(tmpdir(), 'sideband-scope-'))
  t.after(() => rm(cwd, { recursive: true }))
  const git = (...args) => execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid', ...args], { cwd, stdio: 'pipe' })
  const commit = async (file, text) => { await writeFile(path.join(cwd, file), text); git('add', '-A'); git('commit', '-qm', file) }
  git('init', '-q', '-b', 'main')
  await commit('old.txt', 'same text')
  git('switch', '-qc', 'topic')
  git('mv', 'old.txt', 'new å.txt')
  git('commit', '-qm', 'move')
  git('switch', '-q', 'main')
  await commit('elsewhere.txt', 'main moved on')
  git('switch', '-q', 'topic')
  assert.deepEqual(changedFiles('main', cwd).sort(), ['new å.txt', 'old.txt'])
})

test('skipping stays in standalone CI and can be turned off by hand', async () => {
  const [ci, platforms, ...releases] = await Promise.all(['ci', 'check-platforms', 'build-desktop-release', 'release-server'].map(name => read(`.github/workflows/${name}.yml`)))
  assert.match(ci, /workflow_dispatch:\n    inputs:\n      full:\n[^\n]+\n        type: boolean\n        default: false/)
  assert.match(ci, /workflow_call:\n    inputs:\n      full:\n        type: boolean\n        default: true/)
  assert.match(ci, /RUN_EVERYTHING: \$\{\{ inputs\.full \|\| inputs\.benchmarks \}\}/)
  for (const release of releases) assert.doesNotMatch(release, /skip:/)
  assert.match(await read('scripts/ci-scope.mjs'), /skippedChecks\(changedFiles\('origin\/main'\)\)/, 'the whole branch counts, not its last commit')
  const used = [...platforms.matchAll(/contains\(inputs\.skip, '(\w+)'\)/g)].map(match => match[1])
  assert.deepEqual([...new Set(used)].sort(), [...all].sort())
})

test('only main saves Rust caches, under the names and settings that CI restores', async () => {
  const [cache, platforms, windows, ...packages] = await Promise.all(
    ['rust-cache', 'check-platforms', 'windows-test', 'package-desktop', 'package-server'].map(name => read(`.github/workflows/${name}.yml`)))
  const environment = text => text.match(/\nenv:\n((?:  .*\n)+)/)[1].split('\n').filter(line => line.trim() && !line.includes('#'))
  assert.deepEqual(environment(cache), environment(platforms))
  const values = (text, pattern) => [...new Set([...text.matchAll(pattern)].map(match => match[1]))]
  for (const pattern of [/toolchain: (.+)/g, /uses: (dtolnay\/rust-toolchain@\S+)/g, /uses: (Swatinem\/rust-cache@\S+)/g]) {
    assert.equal(values(cache, pattern).length, 1)
    assert.deepEqual(values(cache, pattern), values(platforms, pattern))
  }
  assert.deepEqual(values(cache, /- (os: .+\n +target: .+)/g), values(platforms, /- (os: .+\n +target: .+)/g))
  assert.deepEqual(values(cache, /shared-key: (.+)/g), ['ci-${{ matrix.target }}'])
  assert.deepEqual(values(platforms, /shared-key: (.+)/g), ['ci-${{ matrix.target }}', 'ci-x86_64-pc-windows-msvc'])

  const steps = text => text.split(/^      - /m).filter(step => step.includes('Swatinem/rust-cache@'))
  for (const step of steps(platforms)) assert.match(step, /save-if: false\n/)
  assert.match(steps(windows)[0], /save-if: \$\{\{ github\.ref == 'refs\/heads\/main' \}\}/)
  assert.match(cache, /\n    if: github\.ref == 'refs\/heads\/main'\n/)
  assert.doesNotMatch(cache, /cache-on-failure|pull_request|: write/)
  for (const text of packages) assert.doesNotMatch(text, /rust-cache@/)

  // Both jobs must list the same toolchains when the key is computed.
  for (const job of [cache, ...platforms.split(/^  windows-media:$/m)]) {
    const cached = job.indexOf('Swatinem/rust-cache@')
    const removed = job.indexOf('rustup toolchain uninstall stable')
    assert(removed > 0 && removed < cached)
    assert(!job.slice(0, cached).includes('install nightly'))
  }
})

test('the browser test runners take every test exactly once', async () => {
  const workflow = await read('.github/workflows/check-frontend.yml')
  const shards = workflow.match(/shard: \[([\d, ]+)\]/)[1].split(', ')
  const [, total] = workflow.match(/TEST_SHARD: \$\{\{ matrix\.shard \}\}\/(\d+)\n/)
  // Suites run their body at once, like node:test. Both have tests after them.
  const register = value => {
    const names = []
    const { test: add, describe } = split(value, { test: name => names.push(name), describe: (name, body) => { names.push(name); body() } })
    for (let i = 0; i < 10; i++) add(`first ${i}`)
    for (const suite of ['one', 'two']) {
      describe(suite, () => { for (let i = 0; i < 7; i++) add(`${suite} ${i}`) })
      for (let i = 0; i < 9; i++) add(`after ${suite} ${i}`)
    }
    return names
  }
  assert.equal(register().length, 44)
  assert.deepEqual(shards.flatMap(index => register(`${index}/${total}`)).sort(), register().sort())
  for (const value of ['0/4', '5/4', '2', 'x']) assert.throws(() => split(value))
  // A file that takes test() from node:test would run on every runner.
  const folder = new URL('../apps/desktop/e2e/', import.meta.url)
  for (const file of (await readdir(folder)).filter(name => name.endsWith('.mjs') && name !== 'shard.mjs')) {
    const [, names = ''] = (await readFile(new URL(file, folder), 'utf8')).match(/import \{([^}]+)\} from 'node:test'/) ?? []
    assert.doesNotMatch(names, /\b(test|describe|it|suite)\b/, file)
  }
})
