// Standalone CI only: names the slow extra checks this branch cannot affect.
// Releases never call this. A path that no rule below knows runs everything.
import { execFileSync } from 'node:child_process'
import { appendFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'

// Dependencies and build settings can affect every check, wherever they are.
const everything = /(^|\/)(Cargo\.(toml|lock)|rust-toolchain(\.toml)?)$|(^|\/)\.cargo\//

const unrelated = ['docs/', 'apps/desktop/', 'examples/', 'experiments/', 'fuzz/', 'website/']

// `unaffectedBy` lists folders outside the check's own code and dependencies.
// scripts/ci-scope.test.mjs compares it with the crates' manifests.
export const checks = {
  media: {
    title: 'Optional media checks (all platforms)',
    crates: ['ss-audio', 'ss-video', 'ss-client-core'],
    unaffectedBy: [...unrelated, 'deploy/', 'crates/ss-server/', 'crates/ss-cli/'],
  },
  sessions: {
    title: 'Ten repeats of session revocation (Windows)',
    crates: ['ss-server'],
    unaffectedBy: [...unrelated, 'deploy/', 'crates/ss-cli/', 'crates/ss-video/'],
  },
  chaos: {
    title: 'Reconnect chaos',
    crates: ['ss-server'],
    unaffectedBy: [...unrelated, 'deploy/', 'crates/ss-cli/', 'crates/ss-video/'],
  },
  smoke: {
    title: 'Container smoke',
    crates: ['ss-server', 'ss-cli'],
    unaffectedBy: [...unrelated, 'crates/ss-video/'],
  },
}

export function skippedChecks(files) {
  // No difference from main means there is nothing to judge by.
  if (files.length === 0 || files.some(file => everything.test(file))) return []
  return Object.keys(checks).filter(name => files.every(file =>
    /^[^/]+\.md$/.test(file) || checks[name].unaffectedBy.some(folder => file.startsWith(folder))))
}

export function changedFiles(base, cwd) {
  const git = (...args) => execFileSync('git', args, { cwd, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 })
  const start = git('merge-base', base, 'HEAD').trim()
  // Without rename detection a moved file counts at both its old and new path.
  return git('diff', '--name-only', '--no-renames', '-z', start, 'HEAD').split('\0').filter(Boolean)
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const forced = process.env.RUN_EVERYTHING === 'true'
  const skip = forced ? [] : skippedChecks(changedFiles('origin/main'))
  const lines = skip.length === 0
    ? [`Every check runs${forced ? ', as requested' : ''}.`]
    : ['### Skipped: this branch cannot affect them', '',
      ...skip.map(name => `- ${checks[name].title}`), '',
      'These checks did not run and have not passed. Run them with `gh workflow run ci.yml --ref <branch> -f full=true`.']
  console.log(lines.join('\n'))
  if (skip.length > 0) console.log(`::notice title=Skipped checks::${skip.map(name => checks[name].title).join(', ')}`)
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `skip=${skip.join(' ')}\n`)
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, lines.join('\n') + '\n')
}
