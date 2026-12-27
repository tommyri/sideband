import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import test from 'node:test'
import { checkAlpha } from './check-alpha.mjs'

function candidate(t, fail) {
  t.mock.method(console, 'log', () => {})
  t.mock.method(console, 'error', () => {})
  const calls = []
  const options = {
    head: () => ({ sha: 'candidate', dirty: false }),
    inputs: () => {},
    execute(cmd, args) {
      const command = [cmd, ...args].join(' ')
      calls.push(command)
      if (fail.test(command)) throw new Error('injected failure')
    },
  }
  return { calls, options }
}

test('alpha checks report independent Rust and browser failures in one run', async t => {
  const { calls, options } = candidate(t, /clippy|authorization_audit|pnpm check|test:compact/)
  await assert.rejects(checkAlpha(options), /clippy --locked --workspace --all-targets.*-D warnings.*authorization_audit.*pnpm check.*test:compact/s)
  assert(calls.includes('cargo test --locked --workspace --no-fail-fast'))
  assert(calls.includes('python3 scripts/check-public-repo.py'))
  assert(calls.includes('cargo deny --locked check'))
  assert(calls.includes('just plan-check'))
  assert(calls.some(cmd => cmd.includes('release-gate.test.mjs')))
  assert.deepEqual(calls.filter(cmd => cmd.startsWith('pnpm ')),
    ['pnpm install --frozen-lockfile', 'pnpm check', 'pnpm run test:compact'])
})

test('a failed toolchain check prevents pnpm from touching the checkout', async t => {
  const { calls, options } = candidate(t, /^node scripts\/check-desktop-toolchain/)
  await assert.rejects(checkAlpha(options), /check-desktop-toolchain/)
  assert(!calls.some(cmd => cmd.startsWith('pnpm ')))
  assert(calls.includes('cargo test --locked --workspace --no-fail-fast'))
})

test('an invalid release or a changed checkout cannot get a clean pass', async t => {
  const { options } = candidate(t, /never-match/)
  await checkAlpha(options)
  let sha = 0
  await assert.rejects(checkAlpha({
    ...options,
    inputs() { throw new Error('missing notes') },
    head: () => ({ sha: String(sha++), dirty: false }),
  }), /Alpha version and notes.*Checkout changed/s)
})

test('standalone CI starts platform checks independently and keeps lint failures visible', async () => {
  const workflow = name => readFile(new URL('../.github/workflows/' + name + '.yml', import.meta.url), 'utf8')
  const ci = await workflow('ci')
  assert.match(ci, /workflow_dispatch:/)
  assert.doesNotMatch(ci, /: write|^  (push|pull_request|schedule):/m)
  assert.deepEqual(ci.match(/needs: .+/g), ['needs: scope'], 'only the choice of checks comes first')
  assert.match(ci, /uses: .\/\.github\/workflows\/preflight.yml/)
  assert.match(ci, /uses: .\/\.github\/workflows\/check-platforms.yml/)
  const platforms = await workflow('check-platforms')
  assert.match(platforms, /inputs.only == '' && steps.lints.outcome == 'failure'/)
  assert.doesNotMatch(platforms, /continue-on-error:/)
})
