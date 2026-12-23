// Draws what an app returned. Anything unknown is skipped, so an app can only
// use the parts below, and only Sideband decides what they become.
import { ArrowUpRight, X } from 'lucide-react'
import { createContext, Fragment, use, useEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { Avatar } from './avatars'
import { readPicture } from './read-picture'

interface Host { me: string; fire: (fn: any, ...args: any[]) => Promise<any>; heading?: ReactNode }
export const HostContext = createContext<Host>({ me: '', fire: async () => {} })

const n = (v: unknown, or = 0) => (typeof v === 'number' && Number.isFinite(v) ? Math.max(-1e5, Math.min(1e5, v)) : or)
const s = (v: unknown) => (typeof v === 'string' ? v : typeof v === 'number' ? String(v) : '')
const colour = (v: unknown) => (typeof v === 'string' && /^#[0-9a-f]{3,8}$/i.test(v) ? v : undefined)
const path = (v: unknown) => (typeof v === 'string' && /^[\d\sMmLlHhVvCcSsQqTtAaZz,.eE+-]*$/.test(v) ? v : '')
const web = (v: unknown) => (typeof v === 'string' && /^https:\/\//.test(v) ? v : undefined)
const list = (v: unknown): any[] => (Array.isArray(v) ? v : v === null || v === undefined ? [] : [v])
const words = (v: any): string => (Array.isArray(v) ? v.map(words).join('') : v && typeof v === 'object' ? words(v.children) : s(v))

export function Draw({ node }: { node: any }): ReactNode {
  if (node === null || node === undefined || typeof node === 'boolean') return null
  if (typeof node !== 'object') return s(node)
  if (Array.isArray(node)) return node.map((c, i) => <Draw key={c?.key ?? i} node={c} />)
  const Part = Object.hasOwn(PARTS, node.el) ? PARTS[node.el] : undefined
  const { key, ...props } = node
  return Part ? <Part {...props} /> : null
}
const Kids = ({ of }: { of: any }) => <Draw node={of} />

// ---------- Controls
function Button({ main, does, link, children }: any) {
  const { fire } = use(HostContext), href = web(link), look = `button ${main ? 'main' : ''}`
  if (href) return <a className={look} href={href} target="_blank" rel="noreferrer">{words(children)}<ArrowUpRight size={15} aria-label="opens in your browser" /></a>
  return <button type="button" className={look} onClick={() => fire(does)}>{words(children)}</button>
}

function Tabs({ children, end }: any) {
  const names = Object.keys(children ?? {}), [chosen, choose] = useState(''), { heading } = use(HostContext)
  const now = names.includes(chosen) ? chosen : names[0]
  return (
    <div className="tabs">
      <div className="tabs-bar">
        {heading}
        {names.length > 1 && <div className="switch" role="group" aria-label="View">{names.map((t) => <button key={t} type="button" aria-pressed={t === now} onClick={() => choose(t)}>{t}</button>)}</div>}
        {end && <div className="end"><Draw node={end} /></div>}
      </div>
      {now && <Fragment key={now}><Draw node={children[now]} /></Fragment>}
    </div>
  )
}

function Table({ heads, rows, mine }: any) {
  const columns = list(heads)
  return (
    <div className="table-scroll" tabIndex={0} role="region" aria-label="Table">
      <div className="table" style={{ '--columns': columns.length, '--mine': n(mine, -1) } as CSSProperties}>
      {n(mine, -1) >= 0 && <div className="mine" />}
      <table>
        <thead><tr>{columns.map((h, i) => <th key={i} scope="col"><Draw node={h} /></th>)}</tr></thead>
        {list(rows).map((r, i) => (
          <tbody key={i}>
            <tr><th className="row-title" scope="rowgroup" colSpan={columns.length}><span><i>{i + 1}</i>{s(r?.title)}</span></th></tr>
            <tr>{list(r?.cells).map((c, j) => <td key={j}><Draw node={c} /></td>)}</tr>
          </tbody>
        ))}
      </table>
      </div>
    </div>
  )
}
function Cell({ marked, says, does, children }: any) {
  const { fire } = use(HostContext), look = `cell ${marked ? 'marked' : ''}`
  return does ? <button type="button" className={look} title={s(says)} onClick={() => fire(does)}><Kids of={children} /></button> : <div className={look}><Kids of={children} /></div>
}

function Sheet({ title, says, close, children }: any) {
  const ref = useRef<HTMLDialogElement>(null), { fire } = use(HostContext)
  useEffect(() => { const d = ref.current!, opener = document.activeElement as HTMLElement | null; d.showModal(); return () => { d.close(); opener?.focus() } }, [])
  return (
    <dialog ref={ref} className="sheet" aria-label={s(title)} onCancel={(e) => { e.preventDefault(); void fire(close) }}>
      <header><h2>{s(title)}</h2><button type="button" className="icon" aria-label="Close" onClick={() => fire(close)}><X size={20} /></button>{says && <p>{s(says)}</p>}</header>
      <Kids of={children} />
    </dialog>
  )
}

const label = (key: string) => key.charAt(0).toUpperCase() + key.slice(1)
function Field({ kind, value, set, name, bare }: { kind: any; value: any; set: (v: any) => void; name: string; bare?: string }) {
  const input = kind.t === 'number'
    ? <input inputMode="numeric" className="number" aria-label={bare} value={value ?? ''} onChange={(e) => { const t = e.target.value.replace(/\D/g, ''); set(t === '' ? undefined : Number(t)) }} />
    : <input aria-label={bare} maxLength={kind.a?.max ?? 2000} value={value ?? ''} onChange={(e) => set(e.target.value)} />
  return bare ? input : <label>{label(name)}{input}</label>
}
interface Picture { url: string; lines: any[] }
function Form({ ask, starts, read, check, says, send, does }: any) {
  const { fire } = use(HostContext)
  const [values, setValues] = useState<Record<string, any>>(starts ?? {}), [verdict, setVerdict] = useState<any>(null)
  const [pictures, setPictures] = useState<Picture[]>([]), [busy, setBusy] = useState(false), [problem, setProblem] = useState('')
  const latest = useRef<Picture[]>([]), file = useRef<HTMLInputElement>(null)
  const fields = Object.entries<any>(ask ?? {}), wide = fields.filter(([, k]) => k.t === 'many'), short = fields.filter(([, k]) => k.t !== 'many')

  useEffect(() => {
    if (!check) return
    let current = true
    void fire(check, values).then((r) => { if (current) setVerdict(r?.value) })
    return () => { current = false }
  }, [values])

  async function found(more: Picture[]) {
    latest.current = [...latest.current, ...more]
    setPictures(latest.current)
    const r = await fire(read.does, latest.current.map((p) => p.lines))
    if (r?.value && Object.keys(r.value).length) { setValues((v) => ({ ...v, ...r.value })); setProblem('') } else setProblem('Nothing in that picture looked right. You can type it instead.')
  }
  async function take(files: Iterable<File>) {
    const images = [...files].filter((f) => f.type.startsWith('image/'))
    if (!images.length) return
    setBusy(true); setProblem('')
    try {
      await found(await Promise.all(images.map(async (f) => ({ url: URL.createObjectURL(f), lines: await readPicture(f) }))))
    } catch (e: any) { setProblem(`The picture couldn’t be read. ${e.message}`) } finally { setBusy(false) }
  }
  const takeRef = useRef(take); takeRef.current = take
  useEffect(() => {
    if (!read) return
    const paste = (e: ClipboardEvent) => { if (e.clipboardData?.files.length) { e.preventDefault(); void takeRef.current(e.clipboardData.files) } }
    window.addEventListener('paste', paste)
    return () => { window.removeEventListener('paste', paste); for (const p of latest.current) if (p.url) URL.revokeObjectURL(p.url) }
  }, [])

  const put = (key: string, v: any) => setValues((old) => ({ ...old, [key]: v }))
  async function submit() {
    setBusy(true)
    // Empty numbers in rows count as nothing.
    const full = Object.fromEntries(fields.map(([k, kind]) => [k, kind.t !== 'many' ? values[k] : list(values[k]).map((row) => Object.fromEntries(Object.entries<any>(kind.a).map(([c, ck]) => [c, row[c] ?? (ck.t === 'number' ? 0 : '')])))]))
    const r = await fire(does, full)
    if (r?.refused) setProblem(r.refused)
    setBusy(false)
  }
  return (
    <form onSubmit={(e) => { e.preventDefault(); void submit() }} onDragOver={(e) => { if (read) e.preventDefault() }} onDrop={(e) => { if (read) { e.preventDefault(); void take(e.dataTransfer.files) } }}>
      <div className="form-body">
        {read && (
          <div className="pictures">
            {pictures.map((p, i) => p.url ? <img key={i} src={p.url} alt={`Picture ${i + 1}`} /> : <div key={i} className="sample">Sample {i + 1}</div>)}
            <button type="button" className="drop" onClick={() => file.current!.click()}><strong>{busy ? 'Reading…' : s(read.says)}</strong><span>or drop or choose a file</span></button>
            <input ref={file} type="file" accept="image/*" multiple hidden onChange={(e) => { void take(e.target.files ?? []); e.target.value = '' }} />
          </div>
        )}
        {read && <p className="hint">Read on this computer. The app gets the words, never the pictures. {pictures.length === 0 && <button type="button" className="test-link" onClick={async () => found((await (await fetch('/api/samples')).json()).map((lines: any[]) => ({ url: '', lines })))}>Test room: use sample screenshots</button>}</p>}
        <div className="short">{short.map(([k, kind]) => <Field key={k} name={k} kind={kind} value={values[k]} set={(v) => put(k, v)} />)}</div>
        {wide.map(([k, kind]) => {
          const cols = Object.entries<any>(kind.a), rows = list(values[k])
          const grid = { gridTemplateColumns: `20px ${cols.map(([, c]) => (c.t === 'number' ? '60px' : 'minmax(0,1fr)')).join(' ')}` }
          return (
            <fieldset key={k}>
              <legend>{label(k)}</legend>
              <div className="form-row heads" style={grid}><span />{cols.map(([c, ck]) => <span key={c} className={ck.t}>{label(c)}</span>)}</div>
              {rows.map((row, i) => <div key={i} className="form-row" style={grid}><span>{i + 1}</span>{cols.map(([c, ck]) => <Field key={c} name={c} bare={`${label(c)} ${i + 1}`} kind={ck} value={row[c]} set={(v) => put(k, rows.map((r, j) => (j === i ? { ...r, [c]: v } : r)))} />)}</div>)}
            </fieldset>
          )
        })}
      </div>
      <footer>
        <p role="status" className={problem ? 'bad' : verdict?.ok ? 'good' : ''}>{problem || s(verdict?.says)}{says && <small>{s(says)}</small>}</p>
        <button className="button main" disabled={busy || (check && !verdict?.ok)}>{s(send)}</button>
      </footer>
    </form>
  )
}

// ---------- The scene
// Things move only while you are watching: a scene that was already there when
// you opened it appears settled.
const Watching = createContext({ current: false })
function useEnter(p: any): { className?: string; style?: CSSProperties } {
  const [animate] = useState(use(Watching).current)
  if (!animate || p.moves !== 'enter') return {}
  return { className: 'enter', style: { animationDelay: `${n(p.after)}s`, animationDuration: `${Math.max(0.05, n(p.takes, 0.3))}s` } }
}
const fade = (p: any) => (p.fade === undefined || p.fade === null ? undefined : Math.min(1, Math.max(0, n(p.fade))))
const Named = ({ says }: any) => (says ? <title>{s(says)}</title> : null)

function Box(p: any) { const e = useEnter(p); return <rect className={e.className && 'enter grow'} style={e.style} x={n(p.x)} y={n(p.y)} width={Math.max(0, n(p.w))} height={Math.max(0, n(p.h))} rx={n(p.round)} fill={colour(p.fill)} opacity={fade(p)}><Named says={p.says} /></rect> }
function Circle(p: any) { const e = useEnter(p); return <g {...e}><circle cx={n(p.x)} cy={n(p.y)} r={Math.max(0, n(p.r))} fill={colour(p.fill)} opacity={fade(p)} /></g> }
function Path(p: any) { const e = useEnter(p); return <g {...e}><path d={path(p.d)} fill={colour(p.fill)} opacity={fade(p)}><Named says={p.says} /></path></g> }
function Label(p: any) {
  const e = useEnter(p)
  return <text {...e} x={n(p.x)} y={n(p.y)} dominantBaseline="central" textAnchor={p.align === 'center' ? 'middle' : p.align === 'right' ? 'end' : 'start'} fontSize={Math.max(11, Math.min(48, n(p.size, 14)))} fontWeight={p.bold ? 650 : 450} fill={colour(p.color) ?? 'var(--text)'}>{words(p.children)}</text>
}
const Group = (p: any) => <g transform={`translate(${n(p.x)} ${n(p.y)})`} opacity={fade(p)}><Kids of={p.children} /></g>

function Person(p: any) {
  const { me } = use(HostContext), watching = use(Watching).current, size = Math.max(20, Math.min(96, n(p.size, 48))), r = size / 2
  const id = s(p.member?.id), name = id === me ? 'You' : s(p.member?.name), notes = p.notes ? list(p.notes).map(s) : null
  const wide = notes ? Math.max(size + 6, ...[name, ...notes].map((t) => t.length * 6.6 + 18)) : 0
  const lines = notes ? [name, ...notes] : []
  return (
    <g className="person" style={{ transform: `translate(${n(p.x)}px, ${n(p.y)}px)`, transition: watching && p.moves === 'travel' ? `transform ${n(p.takes, 0.4)}s linear` : undefined }}>
      <g opacity={p.faded ? 0.75 : 1}>
        <circle r={r + 2.5} fill={id === me ? 'var(--coral)' : '#fff'} opacity={p.faded && id !== me ? 0 : 1} />
        <Avatar id={id} name={s(p.member?.name)} x={-r} y={-r} width={size} height={size} />
      </g>
      {notes && <rect x={-wide / 2} y={r + 9} width={wide} height={lines.length * 17 + 7} rx={7} fill="var(--panel)" opacity={0.94} />}
      {lines.map((t, i) => <text key={i} y={r + 21 + i * 17} dominantBaseline="central" textAnchor="middle" fontSize={i === 1 ? 14 : 12} fontWeight={i === 1 ? 650 : 450} fill={i === 1 ? 'var(--text)' : i === 0 && id === me ? 'var(--you)' : 'var(--secondary)'}>{t}</text>)}
    </g>
  )
}

function Scene({ title, says, children }: any) {
  const watching = useRef(false), floats: any[] = []
  const flat = (c: any): any => (Array.isArray(c) ? c.map(flat) : c?.el === 'Float' ? (floats.push(c), null) : c)
  const drawn = flat(children)
  const box = useRef<HTMLDivElement>(null)
  // A resize moves everything at once, without travelling.
  useEffect(() => {
    let t = 0
    const settle = new ResizeObserver(() => { watching.current = false; clearTimeout(t); t = window.setTimeout(() => { watching.current = true }, 300) })
    settle.observe(box.current!)
    return () => { settle.disconnect(); clearTimeout(t) }
  }, [])
  return (
    <div className="scene" ref={box}>
      <svg role="img" aria-label={`${s(title)}. ${s(says)}`}><Watching value={watching}><Draw node={drawn} /></Watching></svg>
      {floats.map((f, i) => <div key={i} className="float" style={{ left: n(f.x), top: n(f.y) }}><Kids of={f.children} /></div>)}
    </div>
  )
}

const PARTS: Record<string, (p: any) => ReactNode> = {
  Column: (p) => <div className="column"><Kids of={p.children} /></div>,
  Row: (p) => <div className="row"><Kids of={p.children} /></div>,
  Text: (p) => <span className={`text ${['title', 'strong', 'note'].includes(p.as) ? p.as : ''}`} style={colour(p.color) ? ({ '--tint': colour(p.color) } as CSSProperties) : undefined} data-tint={!!colour(p.color)}>{words(p.children)}</span>,
  Members: (p) => <span className="members" role="img" aria-label={list(p.of).map((m) => s(m?.name)).join(', ')}>{list(p.of).slice(0, 8).map((m) => <Avatar key={s(m?.id)} id={s(m?.id)} name={s(m?.name)} />)}</span>,
  Button, Tabs, Table, Cell, Sheet, Form, Scene, Group, Box, Circle, Path, Label, Person,
}
