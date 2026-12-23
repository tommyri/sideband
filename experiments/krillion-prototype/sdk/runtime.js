// Runs inside the isolated worker together with the app. Turns the app's
// functions into plain data that Sideband can check and draw.
const value = (t) => (a, b) => ({ t, a: a ?? null, b: b ?? null })
export const text = value('text'), number = value('number'), many = value('many')
export const list = (shape, rules = {}) => ({ kind: 'list', shape, rules })
const when = (w) => (...a) => ({ w, a })
export const submitted = when('submitted'), allSubmitted = when('allSubmitted'), roundEnds = when('roundEnds'), any = when('any')

const E = Symbol('element')
export const jsx = (type, props, key) => ({ [E]: true, type, props, key })
export const jsxs = jsx
export const Fragment = (p) => p.children
export const Column = 'Column', Row = 'Row', Text = 'Text', Button = 'Button', Members = 'Members', Tabs = 'Tabs', Table = 'Table', Cell = 'Cell', Sheet = 'Sheet', Form = 'Form', Scene = 'Scene', Group = 'Group', Box = 'Box', Circle = 'Circle', Path = 'Path', Label = 'Label', Person = 'Person', Float = 'Float'

let instance, slot, effects
const views = new Map()
export function useState(starts) {
  const mine = instance, i = slot++
  if (!(i in mine)) mine[i] = typeof starts === 'function' ? starts() : starts
  return [mine[i], (next) => { mine[i] = typeof next === 'function' ? next(mine[i]) : next }]
}
export function discuss(card) {
  if (!effects) throw new Error('discuss() only works when someone presses something.')
  effects.discuss = card
}
const keep = { add(key, item) {
  if (!effects) throw new Error('Change data when someone presses something, not while drawing.')
  effects.changes.push({ op: 'add', key, item })
} }

function resolve(node, path, view) {
  if (node === null || node === undefined) return null
  if (typeof node === 'function') { view.handlers.set(path, node); return { $f: path } }
  if (typeof node !== 'object') return node
  if (Array.isArray(node)) return node.map((n, i) => resolve(n, `${path}/${n?.[E] && n.key !== undefined ? 'k' + n.key : i}`, view))
  if (!node[E]) return Object.fromEntries(Object.entries(node).map(([k, v]) => [k, resolve(v, `${path}.${k}`, view)]))
  if (typeof node.type === 'function') {
    const at = `${path}<${node.type.name}>`
    if (!view.instances.has(at)) view.instances.set(at, [])
    view.seen.add(at)
    instance = view.instances.get(at); slot = 0
    return resolve(node.type(node.props), at, view)
  }
  const out = { el: node.type }
  if (node.key !== undefined) out.key = String(node.key)
  for (const k in node.props) out[k] = resolve(node.props[k], `${path}.${k}`, view)
  return out
}

let definition
export function app(o) {
  definition = o
  globalThis.app({
    manifest: { name: o.name, about: o.about ?? '', data: o.data ?? {}, round: o.round ?? null, chat: o.chat ?? null, on: o.on ?? [], views: ['line', 'card', 'room'].filter((v) => o[v]) },
    handle(m) {
      const id = `${m.view}:${m.round}`
      if (!views.has(id)) views.set(id, { instances: new Map(), handlers: new Map(), seen: new Set() })
      const view = views.get(id)
      if (m.kind === 'render') {
        view.handlers = new Map(); view.seen = new Set(['root'])
        if (!view.instances.has('root')) view.instances.set('root', [])
        instance = view.instances.get('root'); slot = 0
        const tree = resolve(definition[m.view]({ ...m.look, keep }), m.view, view)
        for (const k of view.instances.keys()) if (!view.seen.has(k)) view.instances.delete(k)
        return { tree }
      }
      // The server refused the change, so the press never happened.
      if (m.kind === 'undo') { if (view.before) view.instances = view.before; return {} }
      view.before = new Map([...view.instances].map(([k, v]) => [k, [...v]]))
      const fn = view.handlers.get(m.fn)
      if (!fn) return { gone: true }
      effects = { changes: [] }
      try { const value = fn(...m.args); return { ...effects, value: value ?? null } } finally { effects = undefined }
    },
  })
}
