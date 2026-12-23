// Plays the three apps that agents built from the docs alone, against the real rules, as four people.
// Then tries to cheat, the way a changed Sideband could. Run: node experiments/agent-test/play.mjs
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { open } from '../sideband-apps/docs/check/room.mjs'
const here = dirname(fileURLToPath(import.meta.url)), out = []
const say = (app, what, got) => out.push([app, what, got])
const could = (p) => p.then(() => 'COULD', (e) => `refused: ${e.message}`)
const step = async (app, what, f) => { try { const r = await f(); say(app, what, r === undefined ? 'ok' : r) } catch (e) { say(app, what, `FAILED: ${e.message}`) } }
const go = (n) => open(join(here, 'apps', n, 'app.tsx'))
const add = (key, item, more) => ({ op: 'add', key, item, ...more })

async function santa(name, f) {
  const r = await go('secret-santa'), all = ['you', 'mina', 'owen', 'jules']
  await r.you.press('Start it, and I’ll draw the names')
  for (const p of all) await r[p].fill({ wish: `wish of ${p}` })
  await f(r, all); r.close()
}
const S = 'secret-santa', hats = ['red', 'green', 'gold'], slips = (p) => hats.flatMap((h) => p.data()[h].all)
const draw = async (r) => { await r.you.press('Draw names'); await r.you.press('Draw names', -1); await r.later(2) }
const jobs = [
  () => santa('play', async (r, all) => {
    await step(S, 'the organiser draws names', () => draw(r))
    await step(S, 'each sees one other person, and nobody themselves', () => { const got = all.map((p) => { const s = slips(r[p]); if (s.length !== 1 || s[0].who.id === p) throw Error(`${p}: ${JSON.stringify(s)}`); return s[0].who.id }); if (new Set(got).size !== 4) throw Error('someone was left out'); return 'ok' })
    await step(S, 'the screen shows the name', async () => { await r.mina.press('Show who I’m buying for'); return r.mina.text().split('\n').slice(3, 6).join(' / ') })
    await step(S, 'open it early by moving the time', () => could(r.you.force({ op: 'set', key: 'revealAt', to: r.now() })))
    await step(S, 'draw again afterwards', () => could(r.you.force({ op: 'shuffle', key: 'red', again: true })))
    await step(S, 'an admin or anyone starts a new round, and sees pairs early', async () => { const c = await could(r.jules.force({ op: 'newRound' })); return `${c}, slips jules sees now: ${slips(r.jules).length}` })
    await step(S, 'Christmas Eve 18:00', async () => { const eve = new Date(new Date(r.now()).getFullYear(), 11, 24, 18).getTime(), before = r.chat.length; await r.later(Math.ceil((eve - r.now()) / 60000) - 1); const early = r.chat.length - before; await r.later(2); return `posted a minute early: ${early}, posted at six: ${r.chat.length - before}` })
  }),
  () => santa('open', async (r, all) => { await draw(r); const eve = new Date(new Date(r.now()).getFullYear(), 11, 24, 18).getTime(); await r.later(Math.ceil((eve - r.now()) / 60000) - 1); const a = slips(r.jules).length; await r.later(2); say(S, 'pairs jules sees a minute before and after six', `${a}, then ${slips(r.jules).length}`) }),
  () => santa('cancel', async (r) => { await step(S, 'a cancelled draw stays quiet on Christmas Eve', async () => { await draw(r); await r.you.press('Start over'); await r.you.press('Yes, start over'); const n = r.chat.length; await r.later(3 * 24 * 60); return r.chat.length === n ? 'ok' : `NO, it posted: ${r.chat.at(-1).text}` }) }),
  () => santa('cheat', async (r, all) => {
    await step(S, 'a changed organiser reads every wish and picks every pair', async () => {
      let read = 0
      for (const h of hats) for (let i = r.you.data()[h].count; i > 0; i--) { await r.you.force({ op: 'shuffle', key: h, again: true }, { op: 'deal', key: h, to: ['you'], each: r.you.data()[h].count }); read = Math.max(read, r.you.data()[h].mine.length) }
      const seen = slips(r.you), left = [...all]
      for (const s of seen) { const h = hats.find((x) => r.you.data()[x].all.some((y) => y.id === s.id)), to = left.find((p) => p !== s.who.id && !(left.length === 2 && left.some((q) => q !== p && q === seen.at(-1).who.id))); left.splice(left.indexOf(to), 1); if (to !== 'you') await r.you.force({ op: 'give', key: h, id: s.id, to }) }
      return `COULD: read ${seen.length} wishes, then gave each to a person of their choice`
    })
  }),
]

const K = 'sketch'
jobs.push(async () => {
  const r = await go(K), P = { you: r.you, mina: r.mina, owen: r.owen, jules: r.jules }
  await step(K, 'three join', async () => { for (const p of [r.you, r.mina, r.owen]) await p.press('Join the game') })
  let who, word
  await step(K, 'the next one gets words to choose from', async () => { who = Object.keys(P).find((p) => P[p].can('I’m ready, show me the words')); await P[who].press('I’m ready, show me the words'); const words = P[who].parts('Button').map((b) => [b.children].flat().join('')).slice(0, 3); await P[who].press(words[0]); word = P[who].data().secret.mine[0].word; return `ok: ${words.join(', ')}` })
  const others = ['you', 'mina', 'owen'].filter((p) => p !== who)
  await step(K, 'the word is not sent to the others', () => ['jules', ...others].some((p) => JSON.stringify(P[p].look()).includes(word) || P[p].data().offers.all.length) ? 'NO, IT IS SENT' : 'ok')
  await step(K, 'a wrong and a right guess', async () => { await P[others[0]].fill({ words: 'a purple submarine' }); await P[others[1]].fill({ words: `The ${word.toUpperCase()}` }) })
  await step(K, 'the one who draws confirms, and points are given', async () => { const b = P[who].parts('Button').map((x) => [x.children].flat(9).join('')).find((x) => x.startsWith('Yes!')); await P[who].press(b); return P.jules.text().split('\n').filter(Boolean).join(' / ').slice(0, 230) })
  await step(K, 'next drawing, by someone who has not drawn', async () => { await P[others[0]].press('Next drawing'); const next = Object.keys(P).find((p) => P[p].can('I’m ready, show me the words')); return next && next !== who ? 'ok' : `next: ${next}` })
  await step(K, 'a changed client gives itself points between turns', async () => { const c = await could(P.jules.force(add('turns', { round: 99, word: 'x', winner: 'jules' }))); return c })
  await step(K, 'a guesser draws on someone else’s paper', async () => { const next = Object.keys(P).find((p) => P[p].can('I’m ready, show me the words')); await P[next].press('I’m ready, show me the words'); const o = Object.keys(P).find((p) => p !== next); return could(P[o].force(add('strokes', { line: [[1, 1], [2, 2]], color: 0, thick: 3 }))) })
  r.close()
})

const C = 'creatures'
jobs.push(async () => {
  const r = await go(C), P = { you: r.you, mina: r.mina, owen: r.owen, jules: r.jules }
  await step(C, 'each opens a pack', async () => { for (const p of Object.values(P)) await p.press('Open your pack'); return `luck ${r.you.data().packs.all.map((p) => p.luck).join(', ')}` })
  await step(C, 'a second pack the same day', async () => `${r.you.can('Open your pack') ? 'BUTTON STILL THERE' : 'no button'}, ${await could(r.you.force(add('packs', { day: r.you.look().round.today, luck: 1 })))}`)
  await step(C, 'the next day there is a new one', async () => { await r.later(24 * 60); return r.you.can('Open your pack') ? 'ok, and yesterday’s are kept: ' + r.you.data().packs.count : 'NO' })
  const pack = (p) => r.you.data().packs.all.find((x) => x.owner.id === p).id
  let offer
  await step(C, 'owen offers a swap to mina, and jules says yes for her', async () => { await r.owen.force(add('offers', { give: pack('owen'), want: pack('mina'), to: 'mina' })); offer = r.you.data().offers.all[0].id; const c = await could(r.jules.force(add('answers', { offer, yes: true }))); await r.mina.press('Swaps (1)'); return `${c}, but it still waits for mina: ${r.mina.can('Swap')}` })
  await step(C, 'mina says yes with the button', async () => { await r.mina.press('Swap'); return /Swapped/.test(r.mina.text()) ? 'ok, swapped' : 'NOT SWAPPED' })
  await step(C, 'a changed client picks its own creature', () => could(r.jules.force(add('packs', { day: r.jules.look().round.today, luck: 1000 }))))
  await step(C, 'a changed client opens packs for other days', () => could(r.jules.force(...Array.from({ length: 200 }, (_, i) => add('packs', { day: 10_000 + i, luck: 1000 })))))
  await step(C, 'a changed client fills the book, so nobody gets packs any more', async () => { let i = 0; for (; i < 30; i++) try { await r.jules.force(...Array.from({ length: Math.min(200, 5000 - r.jules.data().packs.count) }, (_, k) => add('packs', { day: 20_000 + i * 200 + k, luck: 1 }))); if (r.jules.data().packs.count >= 5000) break } catch (e) { return e.message } return r.you.can('Open your pack') ? 'no' : `COULD, in ${i + 1} messages` })
  r.close()
})
await Promise.all(jobs.map((j) => j().catch((e) => say('?', 'stopped', e.stack))))
for (const [a, w, g] of out.sort((x, y) => x[0].localeCompare(y[0]))) console.log(`${a.padEnd(13)} ${w}\n${' '.repeat(14)}→ ${g}`)
