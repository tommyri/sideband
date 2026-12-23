// Plays an app as four people, without a window. The rules are Sideband's own.
// `room` is the engine. Run by itself, this file is what `sideband play` starts,
// in a process that can't use the network or read anything but the app's folder.
import { readFileSync } from 'node:fs'
import { SourceMap } from 'node:module'
import { pathToFileURL } from 'node:url'
import vm from 'node:vm'

const PEOPLE = ['you', 'mina', 'owen', 'jules'], NOON = 1_798_027_200_000
const all = (n, f, out = []) => { if (Array.isArray(n)) n.forEach((c) => all(c, f, out)); else if (n && typeof n === 'object') { if (n.el && f(n)) out.push(n); Object.values(n).forEach((c) => all(c, f, out)) } return out }
const words = (n) => (Array.isArray(n) ? n.map(words).join('') : n && typeof n === 'object' ? words(n.children) : n === null || n === undefined || typeof n === 'boolean' ? '' : String(n))
const label = (k) => { const s = k.replace(/([A-Z])/g, ' $1').toLowerCase(); return s.charAt(0).toUpperCase() + s.slice(1) }

/** What's on the screen, as lines. [Buttons] have brackets, and so does anything else that can be pressed. */
function outline(n, deep = '') {
  if (Array.isArray(n)) return n.flatMap((c) => outline(c, deep))
  if (!n || typeof n !== 'object') return []
  const more = `${deep}  `, off = n.off ? ' (off)' : '', kids = (d = deep) => outline(n.children, d)
  switch (n.el) {
    case 'Text': case 'Label': return [deep + words(n)]
    case 'Button': return [`${deep}[${words(n)}]${off}`]
    case 'Person': return [`${deep}(${n.member?.name ?? '?'})${n.notes?.length ? ` ${n.notes.map(words).join(', ')}` : ''}${n.says && n.does ? ` [${n.says}]` : ''}`]
    case 'Members': return !n.of?.length ? [] : [`${deep}(${(n.of ?? []).map((m) => m?.name).join(', ')})`]
    case 'Field': return [`${deep}${n.label}: ${JSON.stringify(n.value ?? null)}`]
    case 'Form': return [`${deep}Form`, ...Object.entries(n.ask ?? {}).map(([k, v]) => `${more}${n.labels?.[k] ?? label(k)} (${k}: ${v.t}${v.t === 'choice' ? ` ${v.a.join(' | ')}` : ''})`), `${more}[${n.send ?? 'Send'}]`]
    case 'Table': return [...(n.heads ? [deep + n.heads.map(words).join(' | ')] : []), ...(n.rows ?? []).map((r) => deep + (Array.isArray(r) ? r : [r]).map(words).join(' | ')), ...kids()]
    case 'Scene': return [`${deep}Scene “${n.title}”: ${n.says}`, ...kids(more)]
    case 'Tabs': return Object.entries(n.children ?? {}).flatMap(([name, c]) => [`${deep}Tab “${name}”`, ...outline(c, more)])
    case 'Sheet': return [`${deep}Sheet “${n.title}”`, ...(n.says ? [more + n.says] : []), ...kids(more)]
    default: {
      const own = n.says ? [`${deep}${n.does ? `[${n.says}]` : n.says}`] : []
      const rest = Object.entries(n).filter(([k, v]) => !['el', 'children', 'member'].includes(k) && v && typeof v === 'object' && !v.$f).flatMap(([, v]) => outline(v, deep))
      return [...own, ...rest, ...kids()]
    }
  }
}

/** The same `keep` as in an app, for someone who goes around the app's own buttons. */
function anything() {
  const out = [], put = (op, more) => { out.push({ op, ...more }) }
  return [out, {
    add: (key, item, o) => put('add', { key, item, unowned: !!o?.unowned }), edit: (key, id, item) => put('edit', { key, id, item }), remove: (key, id) => put('remove', { key, id }),
    give: (key, id, to) => put('give', { key, id, to }), move: (key, to, id) => put('move', { key, to, id }), set: (key, to) => put('set', { key, to }), more: (key, by) => put('more', { key, by }),
    shuffle: (key, o) => put('shuffle', { key, again: !!o?.again }), deal: (key, to, each) => put('deal', { key, to, each }), newRound: () => put('newRound', {}),
  }]
}

/** `ask` sends one request to ss-apps-room and gives its answer. */
export async function room({ code, manifest, ask, name = 'app.js' }) {
  let state
  // The app's clock is the room's clock, so it gives the same answer at any hour.
  class RoomDate extends Date { constructor(...a) { a.length ? super(...a) : super(RoomDate.now()) } static now() { return state?.now ?? NOON } }
  const start = () => { let d; vm.runInNewContext(code, { app: (x) => { d = x }, Date: RoomDate }, { timeout: 3000, filename: name }); return d }
  const minds = Object.fromEntries(PEOPLE.map((id) => [id, { app: start(), personal: {}, size: { w: 900, h: 700 } }])), chat = []
  const made = manifest ?? JSON.parse(JSON.stringify(minds.you.app.manifest))
  const draw = (id, view) => {
    if (!made.views.includes(view)) throw new Error(`This app has no ${view}.`)
    const m = minds[id]
    return m.app.handle({ kind: 'draw', place: view, view, look: structuredClone(state.looks[id]), size: m.size, personal: structuredClone(m.personal) }).tree
  }
  const send = async (q) => {
    const a = await ask(q)
    if (a.looks) state = a
    // Someone who is looking at an old round keeps looking at it.
    if (a.looks) for (const id of PEOPLE) if (minds[id].round !== undefined) state.looks[id] = (await ask({ round: minds[id].round })).looks[id]
    chat.push(...(a.said ?? []))
    if (a.error) throw new Error(a.error)
    // Nobody's picture may break, also not the ones the script doesn't look at.
    for (const id of PEOPLE) for (const v of made.views) draw(id, v)
  }
  await send({ open: { project: 'play', version: 1, ...made } })

  const person = (id) => {
    const me = minds[id]
    const took = async (r, view) => {
      if (r.gone) throw new Error('That isn’t there any more.')
      Object.assign(me.personal, JSON.parse(JSON.stringify(r.personal ?? {})))
      if (r.changes?.length) try { await send({ by: id, round: me.round, changes: JSON.parse(JSON.stringify(r.changes)) }) } catch (e) { if (view) me.app.handle({ kind: 'undo', place: view }); throw e }
      return r.value
    }
    const fire = (fn, args, view = 'room') => took(me.app.handle({ kind: 'event', place: view, fn: fn.$f, args }), view)
    const within = (el, nth, view) => all(draw(id, view ?? 'room'), (n) => n.el === el).at(nth ?? 0) ?? (() => { throw new Error(`${id} sees no ${el}`) })()
    const pressable = (what, view = 'room') => all(draw(id, view), (n) => (n.el === 'Button' && words(n) === what) || n.says === what)
    const find = (what, nth = 0, view) => pressable(what, view).filter((n) => n.does).at(nth)
    const canPress = () => [...new Set(all(draw(id, 'room'), (n) => n.does?.$f && !n.off && (n.el === 'Button' || n.says)).map((n) => `“${n.el === 'Button' ? words(n) : n.says}”`))].join(', ') || 'nothing'
    return {
      /** Everything on the screen, one line each. */
      sees: (view = 'room') => outline(draw(id, view)).filter((l) => l.trim()).join('\n'),
      /** What this person's computer was sent. A secret must not be in here. */
      gets: () => structuredClone(state.looks[id]),
      can: (what) => { const b = find(what); return !!b && !b.off },
      async press(what, nth) { const b = find(what, nth); if (!b || b.off) throw new Error(`${id} can't press “${what}”. ${b ? 'It’s off.' : `There is: ${canPress()}`}`); await fire(b.does, []) },
      async fill(values, nth) {
        const f = within('Form', nth), extra = Object.keys(values).find((k) => !(k in f.ask))
        if (extra) throw new Error(`The form doesn't ask for “${extra}”, but for ${Object.keys(f.ask).join(', ')}`)
        const full = { ...Object.fromEntries(Object.entries(f.ask).filter(([, k]) => ['text', 'yesNo', 'members', 'many'].includes(k.t)).map(([k, v]) => [k, { text: '', yesNo: false }[v.t] ?? []])), ...f.starts, ...values }
        const missing = Object.entries(f.ask).find(([k, v]) => ['number', 'moment', 'choice'].includes(v.t) && (full[k] === undefined || full[k] === null))
        if (missing) throw new Error(`The form can't be sent without “${missing[0]}”`)
        if (f.check) { const c = await fire(f.check, [full]); if (!c?.ok) throw new Error(`The form can't be sent: ${words(c?.says) || 'check() doesn’t say ok'}`) }
        await fire(f.does, [full])
      },
      async set(what, value) { const f = all(draw(id, 'room'), (x) => x.el === 'Field' && x.label === what)[0]; if (!f) throw new Error(`${id} sees no “${what}”`); await fire(f.does, [value]) },
      async type(command, more = '') { const r = me.app.handle({ kind: 'command', name: command.replace(/^\//, ''), words: more, look: structuredClone(state.looks[id]), personal: structuredClone(me.personal) }); if (r.gone) throw new Error(`There is no /${command}`); await took(r) },
      async draw(line, nth) { const s = all(draw(id, 'room'), (n) => n.el === 'Scene' && n.draws).at(nth ?? 0); if (!s) throw new Error(`${id} can't draw here`); await fire(s.draws, [line]) },
      async pressAt(x, y, nth) { const s = all(draw(id, 'room'), (n) => n.el === 'Scene' && n.press).at(nth ?? 0); if (!s) throw new Error(`${id} can't press the sheet here`); await fire(s.press, [x, y]) },
      async drag(what, x, y, on) { const t = pressable(what).find((n) => n.drops); if (!t) throw new Error(`${id} can't drag “${what}”`); await fire(t.drops, [x, y, on ?? null]) },
      async key(key) { const s = all(draw(id, 'room'), (n) => n.el === 'Scene' && n.keys)[0]; if (!s) throw new Error('Nothing here listens for keys'); await fire(s.keys, [key, true]); await fire(s.keys, [key, false]) },
      /** Goes to an old round with the arrows, or back to the open one. */
      async visit(round) { if (round !== undefined && !state.looks[id].rounds.some((r) => r.number === round)) throw new Error(`There is no round ${round} to go back to. There is: ${state.looks[id].rounds.map((r) => r.number).join(', ')}`); me.round = round; await send({}) },
      resize(w, h) { me.size = { w, h }; for (const v of made.views) draw(id, v) },
      /** Goes around the app's own buttons, as someone who changed their Sideband could. */
      async cheat(does) { const [changes, keep] = anything(); does(keep, structuredClone(state.looks[id])); await send({ by: id, changes: JSON.parse(JSON.stringify(changes)) }) },
      /** The drawing itself, for tools. */
      tree: (view = 'room') => draw(id, view),
      raw: (changes) => send({ by: id, changes }),
    }
  }
  const later = (minutes) => send({ later: Math.round(minutes) })
  return {
    ...Object.fromEntries(PEOPLE.map((id) => [id, person(id)])), manifest: made, chat, later, now: () => state.now,
    async until(time) { const to = new Date(time).getTime(); if (!(to >= state.now)) throw new Error(`It’s already ${new Date(state.now).toISOString().slice(0, 16)}. Time only goes forward.`); await later(Math.ceil((to - state.now) / 60_000)) },
  }
}

// ---------- What `sideband play` runs
if (process.send && process.argv[2] === 'play') {
  const waiting = []
  let begin
  const job = new Promise((ok) => { begin = ok })
  process.on('message', (m) => { if (m.job) begin(m.job); else waiting.shift()(m.answer) })
  const ask = (q) => new Promise((ok) => { waiting.push(ok); process.send({ ask: q }) })
  const { code, map, manifest, script } = await job, lines = new SourceMap(JSON.parse(map)), fresh = () => room({ code, manifest, ask, name: 'app.js' })
  // Where it went wrong, in the author's own files.
  const mine = (l) => l.trim().replace(/app\.js:(\d+):(\d+)/, (_, a, b) => { const o = lines.findEntry(a - 1, b - 1); return o.originalSource ? `${/runtime\.js$/.test(o.originalSource) ? 'runtime.js' : o.originalSource.replace(/^(\.\.\/)+/, '')}:${o.originalLine + 1}:${o.originalColumn + 1}` : _ }).replace(/file:.*\/(?=[^/]+$)/, '')
  const why = (e) => { const at = String(e?.stack ?? '').split('\n').filter((l) => /^\s+at /.test(l) && !/node:|sdk[\\/]play\.js/.test(l)).map(mine).filter((l) => !/runtime\.js/.test(l)).slice(0, 3); return [e?.message ?? String(e), ...at].join('\n    ') }
  const finish = (ok) => process.send({ done: ok }, () => process.exit())
  try {
    if (!script) {
      const r = await fresh()
      for (const v of ['line', 'card', 'room']) if (manifest.views.includes(v)) console.log(`\n${v}, as Alex sees it before anyone has done anything:\n\n${(r.you.sees(v) || '(empty)').replace(/^/gm, '  ')}`)
      for (const [k, c] of Object.entries(manifest.commands)) console.log(`\n/${k} ${c.takes}`.trimEnd() + `  ${c.about}`)
      finish(true)
    } else {
      const text = readFileSync(script, 'utf8'), place = ([n]) => text.search(new RegExp(`export[^\\n]*\\b${n}\\b`))
      const plays = Object.entries(await import(pathToFileURL(script).href)).filter(([, f]) => typeof f === 'function').sort((a, b) => place(a) - place(b))
      if (!plays.length) throw new Error('play.mjs has to export at least one function.')
      let failed = 0
      for (const [name, f] of plays) try { await f(await fresh()); console.log(`✓ ${name}`) } catch (e) { failed++; console.log(`✗ ${name}\n    ${why(e)}`) }
      finish(!failed)
    }
  } catch (e) { console.log(`✗ ${why(e)}`); finish(false) }
}
