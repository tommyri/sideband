// PROTOTYPE. A pretend Sideband server: it keeps the data and the seals, and
// sends each member only what they may see. There is no sign-in: ?as= is trusted.
import { randomUUID } from 'node:crypto'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import type { IncomingMessage, ServerResponse } from 'node:http'
import { join } from 'node:path'
import vm from 'node:vm'
import { build } from 'esbuild'
import type { Plugin } from 'vite'
import { answersChat, general, members, sampleDive, samplePictures } from './samples.ts'

const root = join(import.meta.dirname, '..'), saved = join(root, 'PROTOTYPE-wipe-me.json')
interface When { w: string; a: any[] }
interface Rules { add?: string; perMember?: number; see?: { owner: true; everyone: When }; shows?: 'count' | 'who'; closes?: When }
interface Item { id: string; owner: string; value: any }
interface Message { id: string; who: string; at: string; text: string; about?: unknown; card?: number }
interface Round { lists: Record<string, Item[]>; answers: Message[]; chat: Message[]; posted: boolean; closed: boolean }
interface State { offset: number; rounds: Record<string, Round>; general: Message[] }

let app = { code: '', manifest: null as any, version: 0, error: '' }
let state: State
const listeners = new Map<ServerResponse, string>()

// ---------- Build the app: one file of code, and what it declares
async function buildApp() {
  try {
    const out = await build({
      entryPoints: [join(root, 'app/krillion.tsx')], bundle: true, write: false, format: 'iife', target: 'safari16', jsx: 'automatic', jsxImportSource: 'sideband', logLevel: 'silent',
      alias: { sideband: join(root, 'sdk/runtime.js'), 'sideband/jsx-runtime': join(root, 'sdk/runtime.js') },
    })
    const code = out.outputFiles[0]!.text
    let manifest: any
    vm.runInNewContext(code, { app: (d: any) => { manifest = JSON.parse(JSON.stringify(d.manifest)) } }, { timeout: 1000 })
    app = { code, manifest, version: app.version + 1, error: '' }
  } catch (e: any) {
    app.error = e.errors?.map((x: any) => `${x.location?.file.split('/').pop()}:${x.location?.line} ${x.text}`).join('\n') ?? String(e)
  }
  send()
}

// ---------- Time and rounds
const now = () => new Date(Date.now() + state.offset)
const clock = () => now().toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })
const midnight = (d: Date, days = 0) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + days)
const today = () => app.manifest.round.number + Math.round((+midnight(now()) - +midnight(new Date(app.manifest.round.on + 'T00:00'))) / 864e5)
const message = (who: string, text: string, at = clock(), more: Partial<Message> = {}): Message => ({ id: randomUUID(), who, at, text, ...more })
const item = (owner: string, value: any): Item => ({ id: randomUUID(), owner, value })
const round = (n: number) => (state.rounds[n] ??= { lists: {}, answers: [], chat: [], posted: false, closed: false })
const itemsOf = (r: Round, key: string) => (r.lists[key] ??= [])

/** Starts on the day of the sample dive, or on the real date. */
function fresh(real = false) {
  const { on } = app.manifest.round
  state = { offset: real ? 0 : +new Date(on + 'T00:00') - +midnight(new Date()), rounds: {}, general: general.map((m) => message(m.who, m.text, m.at)) }
  const n = today(), before = round(n - 1), day = round(n)
  for (const who of ['mina', 'owen', 'jules', 'noah']) itemsOf(before, 'dives').push(item(who, sampleDive(who, n - 1, [])))
  Object.assign(before, { posted: true, closed: true })
  if (real) return
  for (const who of ['mina', 'owen', 'jules']) itemsOf(day, 'dives').push(item(who, sampleDive(who, n, [])))
  day.answers = answersChat.map(({ who, at, text, about }) => {
    const answer = n === 160 && about !== undefined ? sampleDive(who, n, []).rounds[about] : undefined
    return message(who, text, at, answer && { about: { title: `Round ${about! + 1}`, text: answer.answer, note: String(answer.points), color: answer.points >= 100 ? '#ffcf70' : '#b79bff', member: members.find((m) => m.id === who) } })
  })
}

// ---------- The rules. The same for every app: nothing here knows about dives.
function holds(when: When, r: Round, viewer: string): boolean {
  if (when.w === 'any') return when.a.some((w) => holds(w, r, viewer))
  if (when.w === 'roundEnds') return r.closed
  if (when.w === 'submitted') return itemsOf(r, when.a[0]).some((i) => i.owner === viewer)
  if (when.w === 'allSubmitted') return members.every((m) => itemsOf(r, when.a[0]).some((i) => i.owner === m.id))
  return false
}
const sees = (rules: Rules, r: Round, viewer: string, owner: string) => !rules.see || owner === viewer || holds(rules.see.everyone, r, viewer)

function valid(kind: any, v: any): string | null {
  if (kind.t === 'text') return typeof v !== 'string' ? 'Expected text.' : v.length > (kind.a?.max ?? 2000) ? 'That text is too long.' : null
  if (kind.t === 'number') return !Number.isInteger(v) ? 'Expected a whole number.' : v < (kind.a?.min ?? -1e9) || v > (kind.a?.max ?? 1e9) ? `${v} is outside the allowed range.` : null
  if (kind.t === 'many') return !Array.isArray(v) || v.length > (kind.b?.max ?? 100) ? 'Too many.' : (v.map((x) => fits(kind.a, x)).find(Boolean) ?? null)
  return 'Unknown value.'
}
const fits = (shape: any, v: any): string | null =>
  !v || typeof v !== 'object' || Object.keys(v).some((k) => !(k in shape)) ? 'Unexpected data.' : (Object.keys(shape).map((k) => valid(shape[k], v[k])).find(Boolean) ?? null)

function add(as: string, n: number, key: string, value: any) {
  const kept = app.manifest.data[key], r = round(n)
  if (!kept || kept.rules.add !== 'anyone') throw new Error('Nobody can add to this.')
  if (n !== today() || (kept.rules.closes && holds(kept.rules.closes, r, as))) throw new Error('This round has closed.')
  if (kept.rules.perMember && itemsOf(r, key).filter((i) => i.owner === as).length >= kept.rules.perMember) throw new Error('You have already added yours.')
  const wrong = fits(kept.shape, value)
  if (wrong) throw new Error(wrong)
  itemsOf(r, key).push(item(as, value))
}

/** Everything one member may know. All that leaves the server goes through here. */
function viewOf(as: string) {
  const person = (id: string) => members.find((m) => m.id === id)!, n = today(), { chat, data, round: naming, name, about } = app.manifest
  round(n)
  return {
    me: person(as), members, today: n, clock: clock(), date: now().toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long' }),
    app: { name, about, version: app.version, error: app.error, round: naming, chat },
    general: state.general,
    rounds: Object.entries(state.rounds).map(([k, r]) => {
      const lists = Object.fromEntries(Object.entries<any>(data).map(([key, { rules }]) => {
        const every = itemsOf(r, key), all = every.filter((i) => sees(rules, r, as, i.owner)).map((i) => ({ ...i.value, id: i.id, owner: person(i.owner) }))
        // In member order, so the order of arrival doesn't leak.
        const who = members.filter((m) => every.some((i) => i.owner === m.id))
        return [key, { all, mine: all.find((i) => i.owner.id === as), count: rules.shows ? every.length : all.length, who: rules.shows === 'who' ? who : [] }]
      }))
      const open = !chat || holds(data[chat.opensWith].rules.see.everyone, r, as)
      return { number: Number(k), closed: r.closed, data: lists, chat: r.chat, answers: open ? r.answers : null }
    }).sort((a, b) => a.number - b.number),
  }
}

/** Looks for sealed answers in what a member received. There should be none. */
function inspect(as: string) {
  const sent = JSON.stringify(viewOf(as)), secrets: string[] = [], own: string[] = []
  for (const r of Object.values(state.rounds)) for (const [key, items] of Object.entries(r.lists)) for (const i of items) {
    const hidden = !sees(app.manifest.data[key].rules, r, as, i.owner)
    for (const s of [i.id, ...i.value.rounds.map((x: any) => x.answer)]) if (s) (hidden ? secrets : own).push(s)
  }
  const sealed = [...new Set(secrets)].filter((s) => !own.includes(s))
  return { sent: JSON.parse(sent), bytes: sent.length, sealed: sealed.length, leaked: sealed.filter((s) => sent.includes(s)) }
}

function tick() {
  if (!app.manifest || !state) return
  const n = today()
  let changed = !state.rounds[n]
  for (const [k, r] of Object.entries(state.rounds)) {
    if (Number(k) < n && !r.closed) { r.closed = true; changed = true }
    if (!r.posted && app.manifest.on.some((o: any) => holds(o.when, r, ''))) {
      r.posted = true; changed = true
      if (itemsOf(r, 'dives').length) state.general.push(message('app', '', clock(), { card: Number(k) }))
    }
  }
  round(n)
  if (changed) send()
}
function send() {
  if (!app.manifest || !state) return
  writeFileSync(saved, JSON.stringify(state))
  for (const [res, as] of listeners) res.write(`data: ${JSON.stringify(viewOf(as))}\n\n`)
}

const body = async (req: IncomingMessage) => {
  const parts: Buffer[] = []
  let size = 0
  for await (const p of req) { size += p.length; if (size > 1e6) throw new Error('That is too large.'); parts.push(p) }
  return Buffer.concat(parts)
}

const actions: Record<string, (as: string, b: any) => void> = {
  change(as, { round: n, changes }) { const before = structuredClone(state); try { for (const c of changes) add(as, n, c.key, c.item) } catch (e) { state = before; throw e } },
  say(as, { round: n, where, text, about }) {
    if (typeof text !== 'string' || !text.trim() || text.length > 2000) throw new Error('Write something first.')
    const m = message(as, text.trim(), clock(), about ? { about } : {}), { chat, data } = app.manifest
    if (where === 'general') return void state.general.push(m)
    if (where === 'answers' && !holds(data[chat.opensWith].rules.see.everyone, round(n), as)) throw new Error('This chat is sealed.')
    round(n)[where === 'answers' ? 'answers' : 'chat'].push(m)
  },
  // Below: the test room, not Sideband
  friend(_, { who }) { const mine = itemsOf(round(today()), 'dives').find((i) => i.owner === 'you'); add(who, today(), 'dives', sampleDive(who, today(), mine?.value.rounds.map((r: any) => r.prompt) ?? [])) },
  undo(_, { who }) { const r = round(today()); r.lists.dives = itemsOf(r, 'dives').filter((i) => i.owner !== who) },
  time(_, { to }) { state.offset = to === 'evening' ? +midnight(now(), 1) - Date.now() - 60000 : +midnight(now(), 1) - Date.now() + 8 * 36e5 },
  restart(_, { real }) { fresh(!!real) },
}

export function sideband(): Plugin {
  return {
    name: 'pretend-sideband',
    async configureServer(server) {
      await buildApp()
      if (app.error) server.config.logger.error(app.error)
      if (existsSync(saved)) state = JSON.parse(readFileSync(saved, 'utf8')); else fresh()
      const timer = setInterval(tick, 1000)
      server.httpServer?.on('close', () => clearInterval(timer))
      server.watcher.on('change', (f) => { if (/\/(app|sdk)\//.test(f)) void buildApp() })
      server.middlewares.use(async (req, res, next) => {
        const url = new URL(req.url!, 'http://x'), as = url.searchParams.get('as') ?? 'you', [, area, name] = url.pathname.split('/')
        const json = (v: unknown, code = 200) => { res.writeHead(code, { 'content-type': 'application/json', 'cache-control': 'no-store' }); res.end(JSON.stringify(v)) }
        if (area === 'app-worker') {
          const code = name === 'app.js' ? app.code : name === 'starter.js' ? readFileSync(join(root, 'sdk/starter.js')) : null
          if (code === null) return json({}, 404)
          // The worker may load one more script, the app, and nothing else.
          res.writeHead(200, { 'content-type': 'text/javascript', 'cache-control': 'no-store', 'content-security-policy': `default-src 'none'; script-src http://${req.headers.host}/app-worker/app.js; worker-src 'none'` })
          return res.end(code)
        }
        if (area !== 'api') return next()
        if (!members.some((m) => m.id === as)) return json({ error: 'Unknown member.' }, 400)
        try {
          if (name === 'live') {
            res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store' })
            listeners.set(res, as); req.on('close', () => listeners.delete(res))
            return void res.write(`data: ${JSON.stringify(viewOf(as))}\n\n`)
          }
          if (name === 'inspect') return json(inspect(as))
          if (name === 'samples') return json(samplePictures(today()))
          if (req.method !== 'POST') return json({}, 405)
          const act = Object.hasOwn(actions, name!) ? actions[name!] : undefined
          if (!act || req.headers['content-type'] !== 'application/json') return json({}, 404)
          act(as, JSON.parse((await body(req)).toString()))
          tick(); send(); json({ ok: true })
        } catch (e: any) { json({ error: e.message }, 400) }
      })
    },
  }
}
