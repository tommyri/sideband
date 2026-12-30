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
  const x = Buffer.from(outer.key, 'base64')
  assert.equal(x.length, 32)
  const known = createPublicKey({
    format: 'jwk',
    key: { kty: 'OKP', crv: 'Ed25519', x: x.toString('base64url') },
  })
  const signed = Buffer.from(`sideband-app-1\n${outer.app}`)
  assert.ok(verify(null, signed, known, Buffer.from(outer.signature, 'base64')))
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
