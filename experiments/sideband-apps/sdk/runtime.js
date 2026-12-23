// Runs inside the isolated worker together with the app. Turns the app's
// functions into plain data that Sideband can check and draw.
const kind = (t) => (a, b) => ({ t, a: a ?? null, b: b ?? null })
export const text = kind('text'), number = kind('number'), yesNo = kind('yesNo'), moment = kind('moment'), member = kind('member'), members = kind('members'), ink = kind('ink'), optional = kind('optional'), many = kind('many')
export const choice = (...options) => ({ t: 'choice', a: options, b: null })
export const list = (shape, { starts, ...rules } = {}) => ({ kind: 'list', shape, rules, starts: starts ?? null })
export const value = (k, { starts, ...rules }) => ({ kind: 'value', value: k, rules, starts: starts ?? null })
export const personal = (k, { starts }) => ({ kind: 'personal', value: k, starts })
const when = (w) => (...a) => ({ w, a })
export const submitted = when('submitted'), allSubmitted = when('allSubmitted'), roundEnds = when('roundEnds'), at = when('at'), every = when('every'), any = when('any')
export const roll = (sides) => ({ chance: Math.floor(sides) })

const E = Symbol('element')
export const jsx = (type, props, key) => ({ [E]: true, type, props, key })
export const jsxs = jsx
export const Fragment = (p) => p.children
export const Column = 'Column', Row = 'Row', Text = 'Text', Button = 'Button', Members = 'Members', Tabs = 'Tabs', Table = 'Table', Cell = 'Cell', Sheet = 'Sheet', Field = 'Field', Form = 'Form', Scene = 'Scene', Group = 'Group', Box = 'Box', Circle = 'Circle', Path = 'Path', Label = 'Label', Person = 'Person', Float = 'Float'

// ---------- State and time
let view, instance, slot, effects
function hook(name, make) {
  if (!instance) throw new Error(`${name}() only works while drawing.`)
  const mine = instance, i = slot++
  if (!(i in mine)) mine[i] = make()
  return [mine, i]
}
export function useState(starts) {
  const [mine, i] = hook('useState', () => (typeof starts === 'function' ? starts() : starts))
  return [mine[i], (next) => { mine[i] = typeof next === 'function' ? next(mine[i]) : next }]
}
export function useFrame(step, running = true) {
  hook('useFrame', () => 0)
  if (running) view.steps.push(step)
}
export function useNow(every) {
  hook('useNow', () => 0)
  view.every = Math.min(view.every || 60000, every === 'second' ? 1000 : 60000)
  return new Date()
}

// ---------- Changes
let definition
const doing = () => { if (!effects) throw new Error('Change things when someone presses something, not while drawing.'); return effects }
const change = (op, more) => { doing().changes.push({ op, ...more }) }
const keep = {
  add: (key, item, o) => change('add', { key, item, unowned: !!o?.unowned }),
  edit: (key, id, item) => change('edit', { key, id, item }),
  remove: (key, id) => change('remove', { key, id }),
  give: (key, id, to) => change('give', { key, id, to }),
  move: (key, to, id) => change('move', { key, to, id }),
  set: (key, to) => { if (definition.data?.[key]?.kind === 'personal') doing().personal[key] = to; else change('set', { key, to }) },
  more: (key, by) => change('more', { key, by }),
  shuffle: (key, o) => change('shuffle', { key, again: !!o?.again }),
  deal: (key, to, each) => change('deal', { key, to, each }),
  newRound: () => change('newRound', {}),
}
export const post = (text) => change('post', { text })
export const postCard = (text) => change('post', { text: text ?? '', card: true })

// ---------- Drawing
function resolve(node, path) {
  if (node === null || node === undefined) return null
  if (typeof node === 'function') { view.handlers.set(path, node); return { $f: path } }
  if (typeof node !== 'object') return node
  if (Array.isArray(node)) return node.map((n, i) => resolve(n, `${path}/${n?.[E] && n.key !== undefined ? 'k' + n.key : i}`))
  if (!node[E]) return Object.fromEntries(Object.entries(node).map(([k, v]) => [k, resolve(v, `${path}.${k}`)]))
  if (typeof node.type === 'function') {
    const at = `${path}<${node.type.name}>`
    if (!view.instances.has(at)) view.instances.set(at, [])
    view.seen.add(at)
    instance = view.instances.get(at); slot = 0
    const drawn = node.type(node.props)
    instance = undefined
    return resolve(drawn, at)
  }
  if (typeof node.type !== 'string') throw new Error('Something that isn’t a component was used as one.')
  const out = { el: node.type }
  if (node.key !== undefined) out.key = String(node.key)
  for (const k in node.props) out[k] = resolve(node.props[k], `${path}.${k}`)
  return out
}
const views = new Map()
const lookOf = (m) => {
  const own = Object.fromEntries(Object.entries(definition.data ?? {}).filter(([, d]) => d.kind === 'personal').map(([k, d]) => [k, m.personal?.[k] ?? d.starts]))
  return { ...m.look.data, ...own, me: m.look.me, members: m.look.members, round: m.look.round, size: m.size ?? { w: 0, h: 0 }, keep }
}
function draw(m) {
  view.handlers = new Map(); view.seen = new Set(['root']); view.steps = []; view.every = 0; view.last = m
  if (!view.instances.has('root')) view.instances.set('root', [])
  instance = view.instances.get('root'); slot = 0
  let drawn
  try { drawn = definition[m.view](lookOf(m)) } finally { instance = undefined }
  const tree = resolve(drawn, m.view)
  for (const k of view.instances.keys()) if (!view.seen.has(k)) view.instances.delete(k)
  return { tree, moving: view.steps.length > 0, every: view.every }
}
export function app(o) {
  if (definition) throw new Error('Call app() once.')
  definition = o
  for (const k of ['me', 'members', 'keep', 'round', 'size']) if (o.data && k in o.data) throw new Error(`data can’t be called “${k}”: Sideband uses that name.`)
  globalThis.app({
    manifest: {
      name: o.name, about: o.about ?? '', icon: o.icon ?? '', data: o.data ?? {}, posts: !!o.posts,
      round: o.round ? { every: o.round.every, name: o.round.name ?? '', number: o.round.number ?? 1, on: o.round.on ?? '' } : null,
      commands: Object.fromEntries(Object.entries(o.commands ?? {}).map(([k, c]) => [k, { about: c.about ?? '', takes: c.takes ?? '' }])),
      on: (o.on ?? []).map((h) => ({ when: h.when, post: h.post ?? null, card: !!h.card, set: h.set ?? {}, unlessEmpty: h.unlessEmpty ?? null, newRound: !!h.newRound })),
      views: ['line', 'card', 'room'].filter((v) => o[v]),
    },
    handle(m) {
      if (m.kind === 'command') {
        const run = Object.hasOwn(definition.commands ?? {}, m.name) ? definition.commands[m.name] : null
        if (!run) return { gone: true }
        effects = { changes: [], personal: {} }
        try { run.does(lookOf(m), m.words); return effects } finally { effects = undefined }
      }
      if (!views.has(m.place)) views.set(m.place, { instances: new Map(), handlers: new Map(), seen: new Set(), steps: [] })
      view = views.get(m.place)
      if (m.kind === 'close') { views.delete(m.place); return {} }
      if (m.kind === 'draw') return draw(m)
      if (m.kind === 'frame') { for (const step of view.steps) step(m.seconds); return draw(view.last) }
      // The server refused the change, so the press never happened.
      if (m.kind === 'undo') { if (view.before) view.instances = view.before; return {} }
      view.before = new Map([...view.instances].map(([k, v]) => [k, [...v]]))
      const fn = view.handlers.get(m.fn)
      if (!fn) return { gone: true }
      effects = { changes: [], personal: {} }
      try { const value = fn(...m.args); return { ...effects, value: value ?? null } } finally { effects = undefined }
    },
  })
}
