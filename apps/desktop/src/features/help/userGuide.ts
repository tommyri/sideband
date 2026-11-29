import { buildIdentity } from '../testing/api'

const guide = 'https://github.com/tommyri/sideband/blob/{ref}/docs/user-guide.md'

/**
 * The guide for a published build's revision. Local builds may come from a commit
 * that was never pushed, so they open the current guide on `main`.
 */
export async function userGuideUrl() {
  let ref = 'main'
  try {
    const { commit, dirty, origin } = await buildIdentity()
    if (origin === 'github-actions' && !dirty && /^[0-9a-f]{40}$/.test(commit)) ref = commit
  } catch {
    // Builds without an identity still have the current guide.
  }
  return guide.replace('{ref}', ref)
}
