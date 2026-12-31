import { readFileSync } from 'node:fs'

import { readVersion } from './read-version.mjs'

// The guides name the version this checkout builds, so a release needs no edits here.
const cargo = readFileSync(new URL('../crates/ss-server/Cargo.toml', import.meta.url), 'utf8')
export const version = readVersion(cargo)
