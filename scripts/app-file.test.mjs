import assert from 'node:assert/strict'
import { createPublicKey, verify } from 'node:crypto'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { definitionOf, keyAt, makeAppFile } from './app-file.mjs'

const CODE = `app({ format: 1, name: 'List', data: { jobs: { list: { what: { text: 'What' } }, see: 'everyone' } }, view: () => [] })`
const ABOUT = { id: 'list', version: '1.0', author: 'Mina', places: ['room'] }

function isSigned({ app, key, signature }) {
  const x = Buffer.from(key, 'base64')
  assert.equal(x.length, 32)
  const known = createPublicKey({
    format: 'jwk',
    key: { kty: 'OKP', crv: 'Ed25519', x: x.toString('base64url') },
  })
  const signed = Buffer.from(`sideband-app-1\n${app}`)
  return verify(null, signed, known, Buffer.from(signature, 'base64'))
}

function folder(t, files) {
  const at = mkdtempSync(join(tmpdir(), 'app-file-'))
  t.after(() => rmSync(at, { recursive: true }))
  for (const [name, text] of Object.entries(files)) writeFileSync(join(at, name), text)
  return at
}

test('a folder becomes a file that is signed, with the rules from its code', (t) => {
  const at = folder(t, {
    'app.js': CODE,
    'app.json': JSON.stringify(ABOUT),
    'icon.png': 'a picture',
  })
  const key = keyAt(join(at, 'keys', 'author.pem'))
  const outer = JSON.parse(makeAppFile(at, key).file)
  assert.deepEqual(Object.keys(outer), ['sideband', 'app', 'key', 'signature'])
  const app = JSON.parse(outer.app)
  assert.deepEqual(app.rules, {
    format: 1,
    name: 'List',
    data: { jobs: { list: { what: { text: 'What' } }, see: 'everyone' } },
  })
  assert.equal(app.code, CODE)
  assert.equal(Buffer.from(app.icon, 'base64').toString(), 'a picture')
  assert.equal(app.picture, undefined)
  assert.ok(isSigned(outer))
  // The same key the next time, or the app couldn't be updated.
  assert.equal(
    JSON.parse(makeAppFile(at, keyAt(join(at, 'keys', 'author.pem'))).file).key,
    outer.key,
  )
})

test('what is missing or wrong is said', (t) => {
  assert.throws(() => definitionOf('1'), /never calls app/)
  assert.throws(() => definitionOf('app({});app({})'), /more than once/)
  const { author: _, ...nobody } = ABOUT
  const at = folder(t, { 'app.js': CODE, 'app.json': JSON.stringify(nobody) })
  assert.throws(() => makeAppFile(at, null), /app.json needs author/)
  writeFileSync(join(at, 'app.json'), JSON.stringify({ ...ABOUT, rules: {} }))
  assert.throws(() => makeAppFile(at, null), /can't have rules/)
})

test('Krillion in the examples makes a file', (t) => {
  const at = folder(t, {})
  const krillion = fileURLToPath(new URL('../examples/apps/krillion', import.meta.url))
  const { file } = makeAppFile(krillion, keyAt(join(at, 'author.pem')))
  const { rules, code } = JSON.parse(JSON.parse(file).app)
  assert.equal(rules.name, 'Krillion')
  assert.equal(rules.data.dives.see, 'added')
  assert.equal(code, readFileSync(join(krillion, 'app.js'), 'utf8'))
})

test('the Krillion that others download is signed, and the same as its folder', (t) => {
  const krillion = fileURLToPath(new URL('../examples/apps/krillion', import.meta.url))
  const outer = JSON.parse(readFileSync(join(krillion, 'krillion.sideband'), 'utf8'))
  // Servers that have it take updates from this key only.
  assert.equal(outer.key, 'ClG9NYHJk+qH4kADVNLz/hfQUSUCE+cEADKH583vzrA=')
  assert.ok(isSigned(outer))
  const { version } = JSON.parse(outer.app)
  const guide = readFileSync(join(krillion, 'README.md'), 'utf8')
  assert.ok(guide.includes(`(version ${version})`), 'README.md has another version')
  // A new version in the folder waits for whoever has the key.
  const { file, about } = makeAppFile(krillion, keyAt(join(folder(t, {}), 'author.pem')))
  if (about.version === version) assert.equal(outer.app, JSON.parse(file).app)
})
