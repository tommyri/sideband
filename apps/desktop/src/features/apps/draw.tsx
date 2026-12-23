/* PROOF OF CONCEPT, never merged. Draws what an app returned. Anything unknown
   is skipped, so an app can only use the parts below, and only Sideband decides
   what they become. Nothing an app returns is ever used as HTML, CSS or a URL
   without being checked here. */
/* eslint-disable */
import { ArrowUpRight, Plus, X } from 'lucide-react'
import {
  createContext, Fragment, use, useEffect, useLayoutEffect, useRef, useState,
  type CSSProperties, type KeyboardEvent as Key, type PointerEvent as Pointer, type ReactNode,
} from 'react'
import { avatarColor } from '../channels/participants'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import { readPicture } from './reader/read-picture'

export interface Host {
  server: string
  me: string
  members: { id: string; name: string }[]
  /** Runs one of the app's functions and saves what it changed. */
  fire: (fn: any, ...args: any[]) => Promise<{ refused?: string; value?: any }>
  /** Asks one of the app's functions for a value. Changes nothing. */
  ask: (fn: any, ...args: any[]) => Promise<any>
}
export const HostContext = createContext<Host>({ server: '', me: '', members: [], fire: async () => ({}), ask: async () => undefined })

const n = (v: unknown, or = 0) => (typeof v === 'number' && Number.isFinite(v) ? Math.max(-1e5, Math.min(1e5, v)) : or)
const s = (v: unknown) => (typeof v === 'string' ? v : typeof v === 'number' ? String(v) : '')
const NAMED: Record<string, string> = { text: 'var(--text)', secondary: 'var(--secondary)', muted: 'var(--muted)', coral: 'var(--coral)', mint: 'var(--mint)', amber: 'var(--amber)', panel: 'var(--panel)', raised: 'var(--panel-raised)', border: 'var(--border)' }
const colour = (v: unknown) => (typeof v !== 'string' ? undefined : /^#[0-9a-f]{3,8}$/i.test(v) ? v : Object.hasOwn(NAMED, v) ? NAMED[v] : undefined)
const list = (v: unknown): any[] => (Array.isArray(v) ? v : v === null || v === undefined ? [] : [v])
const words = (v: any): string => (Array.isArray(v) ? v.map(words).join('') : v && typeof v === 'object' ? words(v.children) : s(v))
const web = (v: unknown) => (typeof v === 'string' && /^https:\/\/[^\s]+$/.test(v) ? v : undefined)
const isFn = (v: any) => !!v && typeof v === 'object' && typeof v.$f === 'string'
/** A drawn line, or a smooth one through points. */
function path(d: unknown) {
  if (typeof d === 'string') return /^[\d\sMmLlHhVvCcSsQqTtAaZz,.eE+-]*$/.test(d) ? d : ''
  const p = list(d).filter((q) => Array.isArray(q)).map((q) => [n(q[0]), n(q[1])] as const)
  if (!p.length) return ''
  if (p.length === 1) return `M${p[0]![0]} ${p[0]![1]}h0.01`
  let out = `M${p[0]![0]} ${p[0]![1]}`
  for (let i = 1; i < p.length - 1; i++) out += `Q${p[i]![0]} ${p[i]![1]} ${(p[i]![0] + p[i + 1]![0]) / 2} ${(p[i]![1] + p[i + 1]![1]) / 2}`
  return `${out}L${p.at(-1)![0]} ${p.at(-1)![1]}`
}

export function Draw({ node }: { node: any }): ReactNode {
  if (node === null || node === undefined || typeof node === 'boolean') return null
  if (typeof node !== 'object') return s(node)
  if (Array.isArray(node)) return node.map((c, i) => <Draw key={c?.key ?? i} node={c} />)
  const Part = Object.hasOwn(PARTS, node.el) ? PARTS[node.el] : undefined
  const { key, ...props } = node
  return Part ? <Part {...props} /> : null
}
const Kids = ({ of }: { of: any }) => <Draw node={of} />
const Face = ({ member }: { member: any }) => {
  const { server } = use(HostContext)
  return <ParticipantAvatar server={server} user={s(member?.id)} name={s(member?.name) || '?'} />
}

// ---------- Controls
function Button({ main, off, does, link, children }: any) {
  const { fire } = use(HostContext), href = web(link), look = `button ${main ? 'primary' : 'secondary'}`
  if (href) return <a className={look} href={href} title={href} target="_blank" rel="noreferrer">{words(children)}<ArrowUpRight size={15} aria-label="opens in your browser" /></a>
  return <button type="button" className={look} disabled={!!off || !isFn(does)} onClick={() => fire(does)}>{words(children)}</button>
}
function Tabs({ children, end }: any) {
  const names = Object.keys(children ?? {}), [chosen, choose] = useState('')
  const now = names.includes(chosen) ? chosen : names[0]
  return (
    <div className="sb-tabs">
      <div className="sb-tabs-bar">
        {names.length > 1 && <div className="sb-switch" role="group" aria-label="View">{names.map((t) => <button key={t} type="button" aria-pressed={t === now} onClick={() => choose(t)}>{t}</button>)}</div>}
        {end && <div className="sb-end"><Draw node={end} /></div>}
      </div>
      {now && <div className="sb-tab" key={now}><Draw node={children[now]} /></div>}
    </div>
  )
}
function Table({ heads, rows, mine }: any) {
  const columns = list(heads), own = n(mine, -1)
  return (
    <div className="sb-table-scroll" tabIndex={0} role="region" aria-label="Table">
      <div className="sb-table" style={{ '--columns': columns.length, '--mine': own } as CSSProperties}>
        {own >= 0 && <div className="sb-mine" />}
        <table>
          <thead><tr>{columns.map((h, i) => <th key={i} scope="col"><Draw node={h} /></th>)}</tr></thead>
          {list(rows).map((r, i) => (
            <tbody key={i}>
              {!Array.isArray(r) && <tr><th className="sb-row-title" scope="rowgroup" colSpan={columns.length}><span><i>{i + 1}</i>{s(r?.title)}</span></th></tr>}
              <tr>{list(Array.isArray(r) ? r : r?.cells).map((c, j) => <td key={j}><Draw node={c} /></td>)}</tr>
            </tbody>
          ))}
        </table>
      </div>
    </div>
  )
}
function Cell({ marked, says, does, children }: any) {
  const { fire } = use(HostContext), look = `sb-cell ${marked ? 'marked' : ''}`
  return isFn(does) ? <button type="button" className={look} title={s(says)} onClick={() => fire(does)}><Kids of={children} /></button> : <div className={look}><Kids of={children} /></div>
}
/** Stays inside the app's own space, so it can never cover Sideband. */
function Sheet({ title, says, close, children }: any) {
  const ref = useRef<HTMLDivElement>(null), { fire } = use(HostContext)
  useEffect(() => { const opener = document.activeElement as HTMLElement | null; ref.current!.focus(); return () => opener?.focus?.() }, [])
  return (
    <div className="sb-curtain" onPointerDown={(e) => { if (e.target === e.currentTarget) void fire(close) }}>
      <div ref={ref} className="sb-sheet" role="dialog" tabIndex={-1} aria-label={s(title)} onKeyDown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); void fire(close) } }}>
        <header><h2>{s(title)}</h2><button type="button" className="icon-button" aria-label="Close" onClick={() => fire(close)}><X size={20} /></button>{says && <p>{s(says)}</p>}</header>
        <div className="sb-sheet-body"><Kids of={children} /></div>
      </div>
    </div>
  )
}

// ---------- Asking for values
const label = (key: string) => key.charAt(0).toUpperCase() + key.slice(1).replace(/([a-z])([A-Z])/g, (_, a, b) => `${a} ${b.toLowerCase()}`)
const empty = (k: any): any => ({ text: '', yesNo: false, members: [], many: [], ink: [] } as any)[k?.t]
const pad = (t: number) => String(t).padStart(2, '0')
function Input({ kind, value, set, name, bare }: { kind: any; value: any; set: (v: any) => void; name: string; bare?: boolean }): ReactNode {
  const { members, me } = use(HostContext), k = kind?.t === 'optional' ? kind.a : kind, max = k?.a?.max
  switch (k?.t) {
    case 'text': return max === undefined || max > 160
      ? <textarea aria-label={name} maxLength={max ?? 2000} rows={3} value={value ?? ''} onChange={(e) => set(e.target.value)} />
      : <input aria-label={name} maxLength={max} value={value ?? ''} onChange={(e) => set(e.target.value)} />
    case 'number': return <Digits name={name} value={value} set={set} negative={!(k.a?.min >= 0)} />
    case 'yesNo': return <input type="checkbox" aria-label={name} checked={!!value} onChange={(e) => set(e.target.checked)} />
    case 'moment': { const d = value ? new Date(value) : null; return <input type="datetime-local" aria-label={name} value={d ? `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}` : ''} onChange={(e) => set(e.target.value ? new Date(e.target.value).getTime() : undefined)} /> }
    case 'choice': { const all = list(k.a).map(s); return all.length <= 4 && !bare
      ? <div className="sb-switch" role="group" aria-label={name}>{all.map((o) => <button key={o} type="button" aria-pressed={o === value} onClick={() => set(o)}>{o}</button>)}</div>
      : <select aria-label={name} value={value ?? ''} onChange={(e) => set(e.target.value)}><option value="" disabled>Choose…</option>{all.map((o) => <option key={o}>{o}</option>)}</select> }
    case 'member': return <select aria-label={name} value={value?.id ?? ''} onChange={(e) => set(members.find((m) => m.id === e.target.value) ?? null)}><option value="">Nobody</option>{members.map((m) => <option key={m.id} value={m.id}>{m.id === me ? 'You' : m.name}</option>)}</select>
    case 'members': return <div className="sb-people">{members.map((m) => { const on = list(value).some((v) => v.id === m.id); return <label key={m.id}><input type="checkbox" checked={on} onChange={() => set(on ? list(value).filter((v) => v.id !== m.id) : [...list(value), m])} />{m.id === me ? 'You' : m.name}</label> })}</div>
    default: return <span className="sb-note">Sideband can’t ask for this yet.</span>
  }
}
function Digits({ name, value, set, negative }: { name: string; value: any; set: (v: any) => void; negative: boolean }) {
  const [text, setText] = useState(value === undefined || value === null ? '' : String(value)), own = useRef(value)
  useEffect(() => { if (value !== own.current) { own.current = value; setText(value === undefined || value === null ? '' : String(value)) } }, [value])
  return <input inputMode="decimal" className="sb-number" aria-label={name} value={text} onChange={(e) => {
    const t = e.target.value.replace(',', '.').replace(negative ? /[^\d.-]/g : /[^\d.]/g, ''), v = t === '' || Number.isNaN(Number(t)) ? undefined : Number(t)
    setText(t); own.current = v; set(v)
  }} />
}
function Field({ label: name, for: kind, value, does }: any) {
  const { fire } = use(HostContext), [now, setNow] = useState(value ?? empty(kind)), slow = kind?.t === 'text' || kind?.t === 'number'
  useEffect(() => { setNow(value ?? empty(kind)) }, [JSON.stringify(value)])
  const send = (v: any) => { if (v !== undefined && JSON.stringify(v) !== JSON.stringify(value)) void fire(does, v) }
  return (
    <div className="sb-field" onBlur={() => slow && send(now)} onKeyDown={(e) => { if (e.key === 'Enter' && slow && !(e.target instanceof HTMLTextAreaElement)) send(now) }}>
      <span>{s(name)}</span><Input kind={kind} name={s(name)} value={now} set={(v) => { setNow(v); if (!slow) send(v) }} />
    </div>
  )
}
interface Picture { url: string; lines: any[] }
function Form({ ask: shape, starts, labels, read, check, says, send, does }: any) {
  const { fire, ask } = use(HostContext), fields = Object.entries<any>(shape ?? {})
  const [values, setValues] = useState<Record<string, any>>(() => Object.fromEntries(fields.map(([k, kind]) => [k, starts?.[k] ?? empty(kind)]))), [verdict, setVerdict] = useState<any>(null)
  const [pictures, setPictures] = useState<Picture[]>([]), [busy, setBusy] = useState(''), [problem, setProblem] = useState('')
  const latest = useRef<Picture[]>([]), file = useRef<HTMLInputElement>(null), root = useRef<HTMLFormElement>(null)
  const nameOf = (k: string) => s(labels?.[k]) || label(k), reads = isFn(read?.does)
  const missing = fields.filter(([k, kind]) => ['number', 'moment', 'choice'].includes(kind.t) && values[k] === undefined).map(([k]) => nameOf(k).toLowerCase())
  // Empty numbers in rows count as nothing.
  const full = Object.fromEntries(fields.filter(([k, kind]) => !(kind.t === 'optional' && (values[k] === undefined || values[k] === ''))).map(([k, kind]) => [k, kind.t !== 'many' ? values[k] : list(values[k]).map((row) => Object.fromEntries(Object.entries<any>(kind.a).map(([c, ck]) => [c, row[c] ?? (ck.t === 'number' ? 0 : empty(ck) ?? null)])))]))

  useEffect(() => {
    if (!isFn(check)) return
    let current = true
    void ask(check, full).then((r) => { if (current) setVerdict(r) })
    return () => { current = false }
  }, [values])
  async function take(files: Iterable<File>) {
    const images = [...files].filter((f) => f.type.startsWith('image/'))
    if (!images.length) return
    setBusy('Reading…'); setProblem('')
    try {
      const more = await Promise.all(images.map(async (f) => ({ url: URL.createObjectURL(f), lines: await readPicture(f) })))
      latest.current = [...latest.current, ...more]
      setPictures(latest.current)
      const found = await ask(read.does, latest.current.map((p) => p.lines))
      if (found && Object.keys(found).length) setValues((v) => ({ ...v, ...found }))
      else setProblem('Nothing in that picture looked right. You can type it instead.')
    } catch (e: any) { setProblem(`The picture couldn’t be read. ${e?.message ?? e}`) } finally { setBusy('') }
  }
  const takeRef = useRef(take); takeRef.current = take
  useEffect(() => {
    if (!reads) return
    const paste = (e: ClipboardEvent) => { if (e.clipboardData?.files.length && root.current?.offsetParent && !(e.target as Element).closest?.('.chat-composer')) { e.preventDefault(); void takeRef.current(e.clipboardData.files) } }
    window.addEventListener('paste', paste)
    return () => { window.removeEventListener('paste', paste); for (const p of latest.current) URL.revokeObjectURL(p.url) }
  }, [])
  const put = (key: string, v: any) => setValues((old) => ({ ...old, [key]: v }))
  return (
    <form ref={root} className="sb-form" onSubmit={async (e) => { e.preventDefault(); setBusy('Sending…'); setProblem(''); const r = await fire(does, full); setBusy(''); if (r.refused) setProblem(r.refused) }}
      onDragOver={(e) => { if (reads) e.preventDefault() }} onDrop={(e) => { if (reads) { e.preventDefault(); void take(e.dataTransfer.files) } }}>
      {reads && (
        <>
          <div className="sb-pictures">
            {pictures.map((p, i) => <img key={i} src={p.url} alt={`Picture ${i + 1}`} />)}
            <button type="button" className="sb-drop" onClick={() => file.current!.click()}><strong>{busy || s(read.says)}</strong><span>or drop or choose a file</span></button>
            <input ref={file} type="file" accept="image/*" multiple hidden onChange={(e) => { void take([...(e.target.files ?? [])]); e.target.value = '' }} />
          </div>
          <p className="sb-hint">Read on this computer. The app gets the words, never the pictures.</p>
        </>
      )}
      <div className="sb-short">{fields.filter(([, k]) => k.t !== 'many').map(([k, kind]) => <div key={k} className="sb-field" data-kind={kind.t}><span>{nameOf(k)}</span><Input name={nameOf(k)} kind={kind} value={values[k]} set={(v) => put(k, v)} /></div>)}</div>
      {fields.filter(([, k]) => k.t === 'many').map(([k, kind]) => {
        const cols = Object.entries<any>(kind.a), rows = list(values[k])
        const grid = { gridTemplateColumns: `20px ${cols.map(([, c]) => (c.t === 'number' ? '64px' : 'minmax(0,1fr)')).join(' ')} 28px` }
        return (
          <fieldset key={k}>
            <legend>{nameOf(k)}</legend>
            <div className="sb-rows" style={grid}><span />{cols.map(([c, ck]) => <span key={c} data-kind={ck.t}>{label(c)}</span>)}<span /></div>
            {rows.map((row, i) => <div key={i} className="sb-rows" style={grid}><span>{i + 1}</span>{cols.map(([c, ck]) => <Input key={c} bare name={`${label(c)} ${i + 1}`} kind={ck} value={row[c]} set={(v) => put(k, rows.map((r, j) => (j === i ? { ...r, [c]: v } : r)))} />)}<button type="button" className="icon-button" aria-label={`Remove row ${i + 1}`} onClick={() => put(k, rows.filter((_, j) => j !== i))}><X size={14} /></button></div>)}
            {rows.length < n(kind.b?.max, 100) && <button type="button" className="sb-add" onClick={() => put(k, [...rows, Object.fromEntries(cols.map(([c, ck]) => [c, empty(ck)]))])}><Plus size={14} /> Add a row</button>}
          </fieldset>
        )
      })}
      <footer>
        <p role="status" className={problem ? 'bad' : verdict?.ok ? 'good' : ''}>{problem || s(verdict?.says)}{says && <small>{s(says)}</small>}</p>
        <button className="button primary" title={missing.length ? `Fill in ${missing.join(', ')}` : undefined} disabled={!!busy || missing.length > 0 || (isFn(check) && !verdict?.ok)}>{s(send) || 'Send'}</button>
      </footer>
    </form>
  )
}

// ---------- The scene
interface Stage { watching: { current: boolean }; point: (e: { clientX: number; clientY: number }) => [number, number]; dragged: { current: boolean } }
const StageContext = createContext<Stage>({ watching: { current: false }, point: () => [0, 0], dragged: { current: false } })
const clamp01 = (v: unknown) => (v === undefined || v === null ? undefined : Math.min(1, Math.max(0, n(v))))

/** Puts a shape in its place, and lets it move, be pressed and be dragged. */
function Thing({ p, grow, turnAt = [0, 0], children, className = '' }: { p: any; grow?: boolean; turnAt?: [number, number]; children: ReactNode; className?: string }) {
  const { watching, point, dragged } = use(StageContext), { fire } = use(HostContext)
  const [animate] = useState(watching.current), [pull, setPull] = useState<[number, number] | null>(null), from = useRef<[number, number]>([0, 0]), moved = useRef(false)
  const x = n(p.x), y = n(p.y), pressable = isFn(p.does), drags = isFn(p.drops)
  const place = `translate(${x + (pull?.[0] ?? 0)}px, ${y + (pull?.[1] ?? 0)}px) translate(${turnAt[0]}px, ${turnAt[1]}px) rotate(${n(p.turn)}deg) scale(${n(p.scale, 1)}) translate(${-turnAt[0]}px, ${-turnAt[1]}px)`
  const enter = animate && p.moves === 'enter'
  const drag = drags ? {
    onPointerDown: (e: Pointer<SVGGElement>) => { e.stopPropagation(); e.currentTarget.setPointerCapture(e.pointerId); from.current = point(e); moved.current = false; setPull([0, 0]) },
    onPointerMove: (e: Pointer<SVGGElement>) => { if (!pull) return; const at = point(e), d: [number, number] = [at[0] - from.current[0], at[1] - from.current[1]]; if (Math.hypot(...d) > 4) moved.current = true; setPull(d) },
    onPointerCancel: () => setPull(null),
    onPointerUp: (e: Pointer<SVGGElement>) => {
      if (!pull) return
      const me = e.currentTarget, end: [number, number] = [x + pull[0], y + pull[1]]
      if (!moved.current) { setPull(null); return }
      dragged.current = true; setTimeout(() => { dragged.current = false })
      const under = document.elementsFromPoint(e.clientX, e.clientY).map((el) => el.closest<SVGGElement>('[data-drop]')).find((el) => el && el !== me && !me.contains(el))
      void fire(p.drops, ...end, under?.dataset.drop).finally(() => setPull(null))
    },
  } : {}
  return (
    <g className={`sb-thing ${className} ${pressable ? 'can-press' : ''} ${drags ? 'can-drag' : ''}`} data-drop={p.id ? s(p.id) : undefined} opacity={clamp01(p.fade)}
      style={{ transform: place, transition: watching.current && !pull && p.moves === 'travel' ? `transform ${n(p.takes, 0.4)}s ease ${n(p.after)}s` : undefined }}
      {...drag}
      {...(pressable && { role: 'button', tabIndex: 0, 'aria-label': s(p.says) || 'Press', onClick: (e: any) => { e.stopPropagation(); if (!dragged.current) void fire(p.does) }, onKeyDown: (e: Key) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); e.stopPropagation(); void fire(p.does) } } })}>
      <g className={enter ? `sb-enter ${grow ? 'grow' : ''}` : undefined} style={enter ? { animationDelay: `${n(p.after)}s`, animationDuration: `${Math.max(0.05, n(p.takes, 0.3))}s` } : undefined}>
        {p.says && <title>{s(p.says)}</title>}
        {children}
      </g>
    </g>
  )
}
const ink = (p: any, fill = 'currentColor') => ({ fill: colour(p.fill) ?? (p.line ? 'none' : fill), stroke: colour(p.line), strokeWidth: p.line ? n(p.thick, 2) : undefined, strokeLinecap: 'round' as const, strokeLinejoin: 'round' as const })
const Box = (p: any) => { const w = Math.max(0, n(p.w)), h = Math.max(0, n(p.h)); return <Thing p={p} grow={h > w * 1.5} turnAt={[w / 2, h / 2]}><rect width={w} height={h} rx={n(p.round)} {...ink(p)} /></Thing> }
const Circle = (p: any) => <Thing p={p}><circle r={Math.max(0, n(p.r))} {...ink(p)} /></Thing>
const Path = (p: any) => <Thing p={p}><path d={path(p.d)} {...ink(p)} /></Thing>
const Group = (p: any) => <Thing p={p}><Kids of={p.children} /></Thing>
const Label = (p: any) => <Thing p={p} className="sb-label"><text dominantBaseline="central" textAnchor={p.align === 'center' ? 'middle' : p.align === 'right' ? 'end' : 'start'} fontSize={Math.max(6, Math.min(200, n(p.size, 14)))} fontWeight={p.bold ? 650 : 450} fill={colour(p.color) ?? 'var(--text)'}>{words(p.children)}</text></Thing>
function Person(p: any) {
  const { me } = use(HostContext), size = Math.max(12, Math.min(160, n(p.size, 48))), r = size / 2
  const id = s(p.member?.id), name = id === me ? 'You' : s(p.member?.name), notes = p.notes ? list(p.notes).map(s).filter(Boolean) : null
  const lines = notes ? [name, ...notes] : [], wide = notes ? Math.max(size + 6, ...lines.map((t) => t.length * 6.6 + 18)) : 0
  return (
    <Thing p={{ ...p, says: p.says ?? name }} className="sb-person">
      <g opacity={p.faded ? 0.6 : 1}>
        <circle r={r + 2.5} fill={id === me ? 'var(--coral)' : '#fff'} opacity={p.faded && id !== me ? 0 : 1} />
        <g className="sb-face" data-color={avatarColor(id)}><circle r={r} /><text dominantBaseline="central" textAnchor="middle" fontSize={r * 0.78} fontWeight={650}>{Array.from(s(p.member?.name).trim()).slice(0, 1).join('').toUpperCase()}</text></g>
      </g>
      {notes && <rect x={-wide / 2} y={r + 9} width={wide} height={lines.length * 17 + 7} rx={7} fill="var(--panel)" opacity={0.94} />}
      {lines.map((t, i) => <text key={i} y={r + 21 + i * 17} dominantBaseline="central" textAnchor="middle" fontSize={i === 1 ? 14 : 12} fontWeight={i === 1 ? 650 : 450} fill={i === 1 ? 'var(--text)' : 'var(--secondary)'}>{t}</text>)}
    </Thing>
  )
}
function Scene({ title, says, w, h, color, press, draws, ink: pen, keys, children }: any) {
  const box = useRef<HTMLDivElement>(null), art = useRef<SVGGElement>(null), watching = useRef(false), dragged = useRef(false), { fire } = use(HostContext)
  const [space, setSpace] = useState({ w: 0, h: 0 }), [line, setLine] = useState<[number, number][] | null>(null), stroke = useRef<[number, number][]>([])
  const own = n(w) > 0 && n(h) > 0, scale = own && space.w ? Math.min(space.w / n(w), space.h / n(h)) : 1
  const left = own ? (space.w - n(w) * scale) / 2 : 0, top = own ? (space.h - n(h) * scale) / 2 : 0
  const floats: any[] = [], flat = (c: any): any => (Array.isArray(c) ? c.map(flat) : c?.el === 'Float' ? (floats.push(c), null) : c), drawn = flat(children)
  // A resize moves everything at once, without travelling.
  useLayoutEffect(() => {
    let t = 0
    const measure = () => { const { clientWidth, clientHeight } = box.current!; setSpace({ w: clientWidth, h: clientHeight }) }
    measure()
    const settle = new ResizeObserver(() => { watching.current = false; measure(); clearTimeout(t); t = window.setTimeout(() => { watching.current = true }, 300) })
    settle.observe(box.current!)
    return () => { settle.disconnect(); clearTimeout(t) }
  }, [])
  const point = (e: { clientX: number; clientY: number }): [number, number] => { const r = box.current!.getBoundingClientRect(), round = (v: number) => Math.round(v * 10) / 10; return [round((e.clientX - r.left - left) / scale), round((e.clientY - r.top - top) / scale)] }
  const draw = isFn(draws) ? {
    onPointerDown: (e: Pointer<SVGSVGElement>) => { if ((e.target as Element).closest('.can-press, .can-drag')) return; e.currentTarget.setPointerCapture(e.pointerId); stroke.current = [point(e)]; setLine(stroke.current) },
    onPointerMove: (e: Pointer<SVGSVGElement>) => { if (!line || stroke.current.length > 1900) return; const at = point(e), last = stroke.current.at(-1)!; if (Math.hypot(at[0] - last[0], at[1] - last[1]) * scale > 2) { stroke.current = [...stroke.current, at]; setLine(stroke.current) } },
    onPointerCancel: () => setLine(null),
    onPointerUp: () => { if (line) void fire(draws, stroke.current).finally(() => setLine(null)) },
  } : {}
  return (
    <div className="sb-scene" ref={box} style={own ? { background: colour(color), '--ratio': `${n(w)} / ${n(h)}` } as CSSProperties : { background: colour(color) }} data-own={own || undefined}>
      <svg role="group" aria-label={`${s(title)}. ${s(says)}`} tabIndex={isFn(keys) ? 0 : undefined} data-draws={isFn(draws) || undefined}
        onClick={isFn(press) ? (e) => { if (!dragged.current) void fire(press, ...point(e)) } : undefined}
        onKeyDown={isFn(keys) ? (e) => { if (e.key === 'Tab' || e.metaKey || e.ctrlKey) return; e.preventDefault(); if (!e.repeat) void fire(keys, e.key, true) } : undefined}
        onKeyUp={isFn(keys) ? (e) => { if (e.key !== 'Tab') void fire(keys, e.key, false) } : undefined}
        {...draw}>
        <g ref={art} transform={`translate(${left} ${top}) scale(${scale})`}>
          <StageContext value={{ watching, point, dragged }}><Draw node={drawn} /></StageContext>
          {line && <path d={path(line)} fill="none" stroke={colour(pen) ?? 'var(--text)'} strokeWidth={6} strokeLinecap="round" strokeLinejoin="round" pointerEvents="none" />}
        </g>
      </svg>
      {floats.map((f, i) => <div key={i} className="sb-float" style={{ left: left + n(f.x) * scale, top: top + n(f.y) * scale }}><Kids of={f.children} /></div>)}
    </div>
  )
}

const PARTS: Record<string, (p: any) => ReactNode> = {
  Column: (p) => <div className="sb-column"><Kids of={p.children} /></div>,
  Row: (p) => <div className="sb-row"><Kids of={p.children} /></div>,
  Text: (p) => <span className={`sb-text ${['title', 'strong', 'note', 'big'].includes(p.as) ? p.as : ''}`} style={colour(p.color) ? { color: colour(p.color) } : undefined}>{words(p.children)}</span>,
  Members: (p) => <span className="sb-members" role="img" aria-label={list(p.of).map((m) => s(m?.name)).join(', ')}>{list(p.of).slice(0, 8).map((m) => <Face key={s(m?.id)} member={m} />)}</span>,
  Button, Tabs, Table, Cell, Sheet, Field, Form, Scene, Group, Box, Circle, Path, Label, Person,
}
void Fragment
