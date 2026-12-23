// Plays every guide as Alex, Mina, Owen and Jules, and tries to cheat.
import assert from 'node:assert/strict'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { open } from './room.mjs'
const guides = join(dirname(fileURLToPath(import.meta.url)), '../guides')
const refused = (p, why) => assert.rejects(p, why)
const done = []
async function play(name, f) { const r = await open(join(guides, `${name}.tsx`)); try { await f(r) } catch (e) { e.message = `${name}: ${e.message}`; throw e } finally { r.close() } done.push(name) }

// ---------- Campfire
await play('campfire/1', async (r) => assert.equal(r.mina.parts('Scene').length, 1))
await play('campfire/2', async (r) => {
  await r.mina.press('Sit down'); await r.you.press('Sit down')
  assert.equal(r.owen.parts('Person').length, 2)
  assert(!r.mina.can('Sit down'))
  await refused(r.mina.force({ op: 'add', key: 'seats', item: { doing: 'twice' } }), /already added yours/)
})
await play('campfire/3', async (r) => {
  assert.match(r.you.text('line'), /The fire is lit/); await r.you.press('Sit down'); assert.match(r.mina.text('line'), /1 by the fire/)
})
await play('campfire/4', async (r) => {
  await r.mina.press('Just here'); await r.mina.press('Making tea'); await r.owen.press('Up for a game')
  assert.deepEqual(r.you.parts('Person').map((p) => p.notes[0]), ['Making tea', 'Up for a game'])
  await refused(r.owen.force({ op: 'edit', key: 'seats', id: r.owen.data().seats.all[0].id, item: { doing: 'Asleep' } }), /not yours/)
  await r.mina.press('Leave'); assert.equal(r.you.data().seats.count, 1)
})

// ---------- Friday dinner
const suggest = async (r) => { await r.mina.fill({ name: 'Tacos' }); await r.owen.fill({ name: 'Soup' }) }
await play('friday-dinner/1', async (r) => { await suggest(r); assert.match(r.you.text(), /Tacos, from Mina/) })
await play('friday-dinner/2', async (r) => {
  await suggest(r); await r.mina.press('Tacos'); await r.jules.press('Tacos'); await r.jules.press('Soup')
  assert.match(r.you.text(), /Tacos\nVotes: 1\nSoup\nVotes: 1/)
})
const secret = async (r) => {
  await suggest(r)
  await r.you.set('Votes open at', r.now() + 60 * 60_000)
  await refused(r.mina.set('Votes open at', r.now()), /not yours/)
  await r.mina.press('Tacos'); await r.owen.press('Tacos'); await r.jules.press('Soup')
  for (const p of [r.you, r.mina]) assert(!JSON.stringify(p.look()).includes(r.jules.data().votes.mine[0].id))
  assert.equal(r.you.data().votes.count, 3); assert.equal(r.you.data().votes.all.length, 0)
  await r.later(61)
  assert.equal(r.you.data().votes.all.length, 3)
  await refused(r.jules.force({ op: 'edit', key: 'votes', id: r.jules.data().votes.mine[0].id, item: { dish: 'x' } }), /closed/)
}
await play('friday-dinner/3', secret)
await play('friday-dinner/4', async (r) => {
  await secret(r)
  assert.deepEqual(r.chat, [{ text: 'The votes are open!', card: 0 }]); assert.match(r.you.text('card'), /Tacos\n3 voted/)
})
await play('friday-dinner/5', async (r) => {
  await r.jules.type('dinner', 'Pie'); assert.deepEqual(r.chat.at(-1), { text: 'Jules suggests Pie for dinner', card: null })
  await secret(r); assert.equal(r.chat.filter((c) => c.card !== null).length, 1)
  await r.mina.force({ op: 'newRound' })
  assert.equal(r.you.look().round.name, 'Dinner 2'); assert.equal(r.you.data().votes.count, 0); assert.equal(r.you.data().dishes.count, 3)
  await r.later(600); assert.equal(r.chat.filter((c) => c.card !== null).length, 1)
})

// ---------- Four in a row
await play('four-in-a-row/1', async (r) => { await r.mina.press('Column 3'); await r.owen.press('Column 3'); assert.equal(r.you.parts('Circle').at(-1).y, 540) })
const sit = async (r) => { await r.mina.press('Play red'); assert(!r.mina.can('Play yellow')); await r.owen.press('Play yellow') }
await play('four-in-a-row/2', async (r) => {
  await sit(r); assert(!r.owen.can('Column 1')); assert(!r.jules.can('Column 1'))
  await refused(r.owen.force({ op: 'add', key: 'discs', item: { column: 0 } }), /can't add/)
  await refused(r.jules.force({ op: 'set', key: 'red', to: { id: 'jules' } }), /not yours/)
  await r.mina.press('Column 1'); await refused(r.mina.press('Column 1')); await r.owen.press('Column 1')
})
const win = async (r) => { await sit(r); for (let i = 0; i < 3; i++) { await r.mina.press('Column 1'); await r.owen.press('Column 2') } await r.mina.press('Column 1'); assert(!r.owen.can('Column 2')) }
await play('four-in-a-row/3', async (r) => { await win(r); assert.match(r.jules.text(), /Mina won!/); assert.match(r.mina.text(), /You won!/) })
await play('four-in-a-row/4', async (r) => {
  await win(r); assert.match(r.you.text('line'), /Mina won/); await r.jules.press('Play again')
  assert.equal(r.you.look().round.name, 'Game 2'); assert.match(r.you.text(), /Two can play/)
})

// ---------- Lone wolf
const deal = async (r) => { for (const p of [r.mina, r.owen, r.jules]) await p.press('Join'); await r.mina.press('Deal') }
await play('lone-wolf/1', async (r) => {
  await deal(r)
  for (const p of [r.mina, r.owen, r.jules]) assert.equal(p.data().deck.all.length, 3)
  assert.equal(r.you.data().deck.all.length, 0); assert.equal(r.you.data().deck.count, 0)
})
const hand = async (r) => {
  await deal(r)
  const first = (p) => `Play ${p.data().deck.mine[0].number}`
  await r.mina.press(first(r.mina)); assert(!JSON.stringify(r.owen.data().table).includes('number')); assert.equal(r.owen.data().table.hidden.length, 1)
  await refused(r.mina.force({ op: 'move', key: 'deck', to: 'table', id: r.mina.data().deck.mine[0].id }), /already added/)
  await refused(r.owen.force({ op: 'add', key: 'table', item: { number: 1 } }), /being moved/)
  await r.owen.press(first(r.owen)); assert.equal(r.owen.data().table.all.length, 2); assert.equal(r.jules.data().table.all.length, 0)
  await r.jules.press(first(r.jules)); assert.equal(r.jules.data().table.all.length, 3)
}
await play('lone-wolf/2', hand)
await play('lone-wolf/3', async (r) => {
  await hand(r); assert.match(r.jules.text(), /lone wolf/i); await r.owen.press('Next hand'); assert.equal(r.mina.data().deck.mine.length, 0)
  assert.equal(r.mina.look().round.name, 'Hand 2')
})
// Is a card really safe from a changed client? The docs say what this prints.
await play('lone-wolf/3', async (r) => {
  await deal(r)
  const r1 = await r.mina.force({ op: 'edit', key: 'deck', id: r.mina.data().deck.mine[0].id, item: { number: 1 } }).then(() => 'could', () => 'could not')
  console.log(`A changed client ${r1} rewrite a card in its own hand.`)
})
console.log(`✓ ${new Set(done).size} steps played`)

// ---------- What the docs say about behaviour
import { mkdirSync, writeFileSync } from 'node:fs'
const tmp = join(guides, '../../.local/docs-facts'); mkdirSync(tmp, { recursive: true })
let facts = 0
async function fact(name, code, f) {
  const file = join(tmp, `${facts++}.tsx`); writeFileSync(file, code)
  const r = await open(file); try { await f(r) } catch (e) { e.message = `${name}: ${e.message}`; throw e } finally { r.close() }
}
const small = (data, more = '') => `import * as s from 'sideband'
const { app, list, value, number, text, at, moment, every, submitted, member, roll, allSubmitted } = s
app({ name: 'Fact', posts: true, data: { ${data} }, room: () => null, ${more} })`
const add = (key, item, more) => ({ op: 'add', key, item, ...more })

await fact('rules: where members have a limit, everything belongs to someone', small(`a: list({ n: number() }, { perMember: 1 }), b: list({ n: number() })`), async (r) => {
  await refused(r.mina.force(add('a', { n: 2 }, { unowned: true })), /must belong to someone/); await r.mina.force(add('a', { n: 1 })); await refused(r.mina.force({ op: 'give', key: 'a', id: r.mina.data().a.mine[0].id, to: null }), /must belong to someone/)
  await r.mina.force(add('b', { n: 2 }, { unowned: true })); assert.equal(r.you.data().b.count, 1)
})
await fact('rules.md: any member can start a round', small('', `round: { every: 'manual' }`), async (r) => { await r.mina.force({ op: 'newRound' }); assert.equal(r.you.look().round.number, 2) })
await fact('rounds: on happens once without a round', small(`t: value(moment(), { starts: null })`, `on: [{ when: at('t'), post: 'Now' }]`), async (r) => {
  for (let i = 0; i < 2; i++) { await r.you.force({ op: 'set', key: 't', to: r.now() + 60_000 }); await r.later(2) }
  assert.equal(r.chat.length, 1)
})
await fact('rounds: once in each round', small(`t: value(moment(), { starts: null })`, `round: { every: 'manual' }, on: [{ when: at('t'), post: 'Now' }]`), async (r) => {
  for (let i = 0; i < 2; i++) { await r.you.force({ op: 'set', key: 't', to: r.now() + 60_000 }); await r.later(2); await r.you.force({ op: 'newRound' }) }
  assert.equal(r.chat.length, 2)
})
await fact('rounds: every() waits for tomorrow if it has passed', small('', `on: [{ when: every('09:00'), post: 'Morning' }]`), async (r) => {
  await r.later(5); assert.equal(r.chat.length, 0); await r.later(24 * 60); assert.equal(r.chat.length, 1); await r.later(60); assert.equal(r.chat.length, 1)
})
await fact('rounds: every() with newRound', small(`a: list({ n: number() })`, `round: { every: 'manual' }, on: [{ when: every('18:00'), post: 'Dinner', newRound: true, unlessEmpty: 'a' }]`), async (r) => {
  await r.mina.force(add('a', { n: 1 })); await r.later(6 * 60 + 1); assert.equal(r.chat.length, 1); assert.equal(r.you.look().round.number, 2); assert.equal(r.you.data().a.count, 0)
  await r.mina.force(add('a', { n: 2 })); await r.later(24 * 60); assert.equal(r.chat.length, 2)
})
await fact('rounds: a day starts empty, forever lasts, an old round is closed', small(`a: list({ n: number() }), b: list({ n: number() }, { lasts: 'forever' })`, `round: { every: 'day', number: 160, on: '2026-12-22' }`), async (r) => {
  assert.equal(r.you.look().round.number, 161); await r.mina.force(add('a', { n: 1 }), add('b', { n: 1 })); await r.later(24 * 60)
  assert.equal(r.you.data().a.count, 0); assert.equal(r.you.data().b.count, 1)
})
await fact('data: all or nothing', small(`a: list({ n: number({ max: 5 }) })`), async (r) => { await refused(r.mina.force(add('a', { n: 1 }), add('a', { n: 9 })), /outside the allowed range/); assert.equal(r.you.data().a.count, 0) })
await fact('data: fields nobody described are refused', small(`a: list({ n: number() })`), async (r) => refused(r.mina.force(add('a', { n: 1, x: 1 })), /isn't part of this/))
await fact('data: more counts both', small(`v: value(number(), { starts: 0 })`), async (r) => { await r.mina.force({ op: 'more', key: 'v', by: 1 }); await r.owen.force({ op: 'more', key: 'v', by: 1 }); assert.equal(r.you.data().v, 2) })
await fact('data: roll in a value', small(`v: value(number(), { starts: 0 })`), async (r) => { await r.mina.force({ op: 'set', key: 'v', to: { chance: 6 } }); assert(r.you.data().v >= 1 && r.you.data().v <= 6) })
await fact('rules: hidden things are not mentioned without shows', small(`a: list({ n: number() }, { see: 'owner' }), b: list({ n: number() }, { see: 'owner', shows: 'count' })`), async (r) => {
  await r.mina.force(add('a', { n: 1 }), add('b', { n: 1 })); const d = r.you.data()
  assert.deepEqual([d.a.count, d.a.who.length, d.a.hidden.length, d.b.count, d.b.who.length], [0, 0, 0, 1, 0])
})
await fact('rules: only a manager deals unless you say otherwise', small(`a: list({ n: number() }, { starts: [{ n: 1 }] })`), async (r) => { await refused(r.mina.force({ op: 'shuffle', key: 'a' }), /can't deal/); await r.you.force({ op: 'shuffle', key: 'a' }) })
await fact('rules: listed', small(`a: list({ to: member() }, { see: { listed: 'to' } })`), async (r) => {
  await r.mina.force(add('a', { to: { id: 'owen' } })); assert.deepEqual([r.mina, r.owen, r.jules].map((p) => p.data().a.all.length), [1, 1, 0])
})
await fact('rules: once', small(`a: list({ n: number() }, { once: 'n' })`), async (r) => { await r.mina.force(add('a', { n: 1 })); await r.mina.force(add('a', { n: 2 })); await refused(r.mina.force(add('a', { n: 1 })), /already added that one/) })
await fact('limits: posts', small(''), async (r) => { await refused(r.mina.force({ op: 'post', text: 'x'.repeat(1501) }), /too long/); await r.mina.force({ op: 'post', text: 'x'.repeat(1500) }) })
await fact('data: in order, and each sees what came before', small(`t: value(moment(), { starts: null }), a: list({ n: number() }, { closes: at('t') })`), async (r) => { await refused(r.mina.force({ op: 'set', key: 't', to: 5 }, add('a', { n: 1 })), /has closed/); await r.mina.force(add('a', { n: 1 }), { op: 'set', key: 't', to: 5 }); assert.equal(r.you.data().a.count, 1) })
await fact('rules: a time can close itself', small(`t: value(moment(), { starts: null, closes: at('t') })`), async (r) => { const set = (to) => ({ op: 'set', key: 't', to }); await r.mina.force(set(r.now() + 120_000)); await r.mina.force(set(r.now() + 60_000)); await r.later(2); await refused(r.you.force(set(r.now() + 60_000)), /has closed/) })
await fact('rounds: a time still comes after the round, unless it is emptied', small(`t: value(moment(), { starts: null }), a: list({ n: number() }, { see: { owner: true, everyone: at('t') } })`, `round: { every: 'manual' }, on: [{ when: at('t'), post: 'now' }]`), async (r) => {
  for (const empty of [false, true]) { await r.mina.force({ op: 'set', key: 't', to: r.now() + 60_000 }); if (empty) await r.mina.force({ op: 'set', key: 't', to: null }); await r.mina.force({ op: 'newRound' }); await r.later(2); assert.equal(r.chat.length, 1) }
})
await fact('rounds: newRound comes last', small(`a: list({ n: number() })`, `round: { every: 'manual' }`), async (r) => { await refused(r.mina.force({ op: 'newRound' }, add('a', { n: 1 })), /round has closed/); await r.mina.force(add('a', { n: 1 }), { op: 'newRound' }); assert.equal(r.you.look().round.number, 2) })
await fact('rounds: days pass without a date', small(`a: list({ n: number() })`, `round: { every: 'day' }`), async (r) => { await r.later(24 * 60); assert.equal(r.you.look().round.number, 2); await r.later(24 * 60); assert.equal(r.you.look().round.number, 3) })
await fact('rules: deal and give follow perMember', small(`a: list({ n: number() }, { starts: [{ n: 1 }, { n: 2 }, { n: 3 }], perMember: 1, change: 'anyone' })`), async (r) => { const deal = (to, each) => r.mina.force({ op: 'deal', key: 'a', to, each }); await refused(deal(['mina'], 2), /already added yours/); await deal(['mina', 'owen'], 1); assert.equal(r.mina.data().a.mine.length, 1); await refused(r.mina.force({ op: 'give', key: 'a', id: r.mina.data().a.all.find((x) => !x.owner).id, to: 'mina' }), /already added yours/) })
await fact('safety: a roll in a list, and a number instead of a roll', small(`a: list({ n: number() })`), async (r) => { await r.mina.force(add('a', { n: { chance: 6 } })); await r.mina.force(add('a', { n: 6 })); const [x, y] = r.you.data().a.all; assert(x.n >= 1 && x.n <= 6); assert.equal(y.n, 6) })
await fact('safety: anyone can add while the turn is empty', small(`turn: value(member(), { starts: null, change: { only: 'turn' } }), a: list({ n: number() }, { add: { only: 'turn' } })`), async (r) => { await r.jules.force(add('a', { n: 1 })); await r.mina.force({ op: 'set', key: 'turn', to: 'mina' }); await refused(r.jules.force(add('a', { n: 2 })), /can't add/) })

await fact('rounds: set can draw a number', small(`pick: value(number(), { starts: 0 })`, `on: [{ when: every('13:00'), set: { pick: roll(6) } }]`), async (r) => { await r.later(60); const n = r.you.data().pick; assert(n >= 1 && n <= 6) })
await fact('testing: going back to an old round', small(`a: list({ n: number() }), b: list({ n: number() }, { lasts: 'forever' })`, `round: { every: 'manual' }`), async (r) => {
  await r.mina.force(add('a', { n: 1 }), { op: 'newRound' }); await r.mina.visit(1); assert.deepEqual([r.mina, r.owen].map((p) => [p.look().round.number, p.look().round.closed, p.data().a.count]), [[1, true, 1], [2, false, 0]])
  await r.owen.force(add('b', { n: 1 })); assert.equal(r.mina.data().b.count, 1); assert.equal(r.mina.look().round.number, 1); await r.mina.visit(); assert.equal(r.mina.look().round.number, 2); await refused(r.mina.visit(9), /no round 9/)
})
console.log(`✓ ${facts} claims about behaviour hold`)

// ---------- The play command, as an author runs it
import { execFileSync } from 'node:child_process'
import { copyFileSync, rmSync } from 'node:fs'
const dinner = join(tmp, 'dinner'); mkdirSync(dinner, { recursive: true })
copyFileSync(join(guides, 'friday-dinner/3.tsx'), join(dinner, 'app.tsx')); copyFileSync(join(guides, 'friday-dinner/play.mjs'), join(dinner, 'play.mjs'))
const command = () => execFileSync(process.execPath, [join(guides, '../../sideband.mjs'), 'play', dinner], { encoding: 'utf8' })
assert.match(command(), /✓ votesStaySecretUntilItsTime\n✓ nobodyVotesTwice/)
// The script may be a stranger's: no files but its own, no network, no programs, no secrets from the terminal.
writeFileSync(join(dinner, 'play.mjs'), `export async function one({ later }) { await later(9999) }\nexport async function two({ now }) { if (new Date(now()).toISOString() !== '2026-12-23T12:00:00.000Z') throw Error('the clock went on') }`)
assert.match(command(), /✓ one\n✓ two/)
writeFileSync(join(dinner, 'play.mjs'), `import fs from 'node:fs'; import net from 'node:net'; import cp from 'node:child_process'
const denied = async (f) => { try { await f() } catch (e) { if (e.code === 'ERR_ACCESS_DENIED') return; throw e } throw Error('it could: ' + f) }
export async function locked() {
  await denied(() => fs.readFileSync(${JSON.stringify(fileURLToPath(import.meta.url))})); await denied(() => fs.writeFileSync('x', '')); await denied(() => cp.execFileSync(process.execPath))
  await denied(() => new Promise((ok, no) => net.connect(9, '127.0.0.1').on('connect', ok).on('error', no)))
  if (process.env.HOME || process.env.PATH) throw Error('it got the environment')
}`)
assert.match(command(), /✓ locked/)
rmSync(dinner, { recursive: true })
console.log('✓ the play command works, and its script is locked in')

