// PROTOTYPE. A stand-in for the Sideband window, to try the Krillion app in.
import './style.css'
import { ArrowRight, ChevronDown, ChevronLeft, ChevronRight, Eye, Hash, Headphones, House, Lock, LockOpen, Menu, MessageSquare, Mic, Moon, RotateCcw, Send, Settings, Sun, Volume2, X } from 'lucide-react'
import { StrictMode, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { Avatar } from './avatars'
import { Draw, HostContext } from './draw'
import { AppWorker } from './worker'

const as = new URLSearchParams(location.search).get('as') ?? 'you'
type Live = any
async function post(what: string, body: object) {
  const res = await fetch(`/api/${what}?as=${as}`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) })
  if (!res.ok) throw new Error((await res.json()).error)
}
const people = (names: string[]) => (names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`)

/** One view of the app: asks the worker what to draw, and draws it. */
function AppView({ view, live, round, worker, heading, onDiscuss, onError }: { view: 'line' | 'card' | 'room'; live: Live; round: number; worker: AppWorker; heading?: ReactNode; onDiscuss?: (card: any) => void; onError: (e: string) => void }) {
  const [tree, setTree] = useState<any>(null), [size, setSize] = useState<{ w: number; h: number } | null>(null), box = useRef<HTMLDivElement>(null), turn = useRef(0)
  const data = live.rounds.find((r: any) => r.number === round)
  useLayoutEffect(() => {
    const measure = () => { const { width, height } = box.current!.getBoundingClientRect(); setSize((o) => (o?.w === Math.round(width) && (view !== 'room' || o.h === Math.round(height)) ? o : { w: Math.round(width), h: Math.round(height) })) }
    measure()
    const watch = new ResizeObserver(measure); watch.observe(box.current!); return () => watch.disconnect()
  }, [])
  const look = data && size && { ...data.data, me: live.me, members: live.members, round: { number: round, closed: data.closed }, size }
  const draw = async () => {
    if (!look) return
    const mine = ++turn.current
    try { const r = await worker.call({ kind: 'render', view, round, look }); if (mine === turn.current) { setTree(r.tree); onError('') } } catch (e: any) { onError(e.message) }
  }
  const drawRef = useRef(draw); drawRef.current = draw
  useEffect(() => { void draw() }, [live, size, worker, round])
  const host = useMemo(() => ({
    me: live.me.id, heading,
    async fire(fn: any, ...args: any[]) {
      if (!fn?.$f) return
      try {
        const r: any = await worker.call({ kind: 'event', view, round, fn: fn.$f, args })
        if (r.changes?.length) try { await post('change', { round, changes: r.changes }) } catch (e: any) { await worker.call({ kind: 'undo', view, round }); r.refused = e.message }
        if (r.discuss) onDiscuss?.(r.discuss)
        await drawRef.current()
        return r
      } catch (e: any) { onError(e.message) }
    },
  }), [live, worker, round, heading])
  return <div ref={box} className={`app-view ${view}`}><HostContext value={host}><Draw node={tree} /></HostContext></div>
}

const About = ({ card }: { card: any }) => (
  <div className="about">{card.member && <Avatar id={String(card.member.id)} name={String(card.member.name)} />}<span><small>{String(card.title)}</small><strong>{String(card.text)}</strong></span>{card.note && <b className="text" data-tint style={{ '--tint': /^#[0-9a-f]{6}$/i.test(card.color) ? card.color : '#c4d2dc' } as any}>{String(card.note)}</b>}</div>
)

function Messages({ items, live, card }: { items: any[]; live: Live; card?: (round: number) => ReactNode }) {
  const end = useRef<HTMLDivElement>(null)
  useEffect(() => { end.current?.scrollIntoView({ block: 'end' }) }, [items.length])
  return (
    <div className="messages">
      {items.map((m) => {
        const from = live.members.find((x: any) => x.id === m.who)
        return (
          <article key={m.id}>
            {from ? <Avatar id={from.id} name={from.name} /> : <span className="app-icon"><AppIcon /></span>}
            <div><header><strong>{from?.name ?? live.app.name}</strong>{!from && <em>APP</em>}<time>{m.at}</time></header>{m.about && <About card={m.about} />}{m.card ? card?.(m.card) : <p>{m.text}</p>}</div>
          </article>
        )
      })}
      <div ref={end} />
    </div>
  )
}
const AppIcon = () => <svg viewBox="0 0 38 38" aria-hidden="true"><rect width="38" height="38" rx="10" fill="#174866" /><path d="m8 14 10-6 10 5 3 10-6 7 1-8-8-5Z" fill="#ff9d88" /><circle cx="14" cy="14" r="1.6" fill="#fff" /></svg>

function Composer({ hint, send, about, clear }: { hint: string; send: (text: string) => Promise<void>; about?: any; clear?: () => void }) {
  const [text, setText] = useState(''), [problem, setProblem] = useState(''), field = useRef<HTMLTextAreaElement>(null)
  useEffect(() => { if (about) field.current?.focus() }, [about])
  const go = async () => { if (!text.trim()) return; try { await send(text); setText(''); setProblem('') } catch (e: any) { setProblem(e.message) } }
  return (
    <form className="composer" onSubmit={(e) => { e.preventDefault(); void go() }}>
      {about && <div className="attached"><About card={about} /><button type="button" className="icon" aria-label="Remove" onClick={clear}><X size={16} /></button></div>}
      {problem && <p className="bad" role="alert">{problem}</p>}
      <div><textarea ref={field} rows={1} aria-label={hint} placeholder={hint} value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); void go() } }} /><button className={`icon send ${text.trim() ? 'ready' : ''}`} aria-label="Send"><Send size={18} /></button></div>
    </form>
  )
}

function Window() {
  const [live, setLive] = useState<Live>(null), [worker, setWorker] = useState<AppWorker | null>(null)
  const [channel, setChannel] = useState<'krillion' | 'general'>('krillion'), [chosen, choose] = useState<number | null>(null)
  const [panel, setPanel] = useState(innerWidth > 700), [side, setSide] = useState<'chat' | 'answers'>('answers'), [about, setAbout] = useState<any>(null)
  const [menu, setMenu] = useState(false), [error, setError] = useState(''), [received, setReceived] = useState<any>(null)
  const [theme, setTheme] = useState(new URLSearchParams(location.search).get('theme') ?? 'dark')
  useEffect(() => { const e = new EventSource(`/api/live?as=${as}`); e.onmessage = (m) => setLive(JSON.parse(m.data)); return () => e.close() }, [])
  useEffect(() => { document.documentElement.dataset.theme = theme }, [theme])
  const version = live?.app.version
  useEffect(() => { if (version === undefined) return; const w = new AppWorker(version); setWorker(w); setError(''); return () => w.stop() }, [version])
  useEffect(() => { if (received) void inspect() }, [live])
  const inspect = async () => setReceived(await (await fetch(`/api/inspect?as=${as}`)).json())
  if (!live || !worker) return null

  const round = chosen ?? live.today, r = live.rounds.find((x: any) => x.number === round) ?? live.rounds.at(-1)
  const at = live.rounds.indexOf(r), { round: naming, chat } = live.app, title = `${naming.name} ${r.number}`
  const step = (by: number) => { const next = live.rounds[at + by]; if (next) { choose(next.number === live.today ? null : next.number); setAbout(null) } }
  const open = (n: number) => { choose(n === live.today ? null : n); setChannel('krillion'); setMenu(false) }
  const inside = r.data[chat.opensWith].who, others = inside.filter((m: any) => m.id !== as).map((m: any) => m.name)
  const app = (view: 'line' | 'card' | 'room', n: number, more = {}) => <AppView key={`${view}${n}`} view={view} round={n} live={live} worker={worker} onError={setError} {...more} />
  const discuss = (card: any) => { setAbout(card); setSide('answers'); setPanel(true) }
  const heading = (
    <div className="heading">
      <strong>{title}</strong>
      <button type="button" className="icon" aria-label={`Previous ${naming.name.toLowerCase()}`} disabled={at === 0} onClick={() => step(-1)}><ChevronLeft size={18} /></button>
      <button type="button" className="icon" aria-label={`Next ${naming.name.toLowerCase()}`} disabled={at === live.rounds.length - 1} onClick={() => step(1)}><ChevronRight size={18} /></button>
      <small>{r.closed ? 'Closed · open to everyone' : `Today · closes at ${naming.day === '00:00' ? 'midnight' : naming.day}`}</small>
    </div>
  )

  return (
    <div className="page">
      <svg width="0" height="0" style={{ position: 'absolute' }}><defs><clipPath id="round"><circle cx="24" cy="24" r="24" /></clipPath></defs></svg>
      <div className={`window ${menu ? 'menu-open' : ''}`}>
        <nav className="rail" aria-label="Servers"><span className="logo">S</span><span className="server">NS</span></nav>
        <nav className="channels" aria-label="Channels">
          <header><h1>Night Shift</h1><ChevronDown size={16} /></header>
          <div className="channel-list">
            <span className="channel"><House size={18} />Welcome</span><span className="channel"><MessageSquare size={18} />Direct messages</span>
            <h2>CHANNELS</h2>
            <button type="button" className="channel" aria-current={channel === 'general' ? 'page' : undefined} onClick={() => { setChannel('general'); setMenu(false) }}><Hash size={18} />general</button>
            <span className="channel"><Volume2 size={18} />Green Room</span>
            <h2>GAME NIGHT</h2>
            <button type="button" className="channel" aria-current={channel === 'krillion' ? 'page' : undefined} onClick={() => open(live.today)}><Hash size={18} />krillion</button>
            {app('line', live.today)}
            <span className="channel"><Hash size={18} />maps</span><span className="channel"><Volume2 size={18} />Backstage</span>
          </div>
          <footer><Avatar id={live.me.id} name={live.me.name} /><span><strong>{live.me.name}</strong><small>Online</small></span><Mic size={18} /><Headphones size={18} /><Settings size={18} /></footer>
        </nav>
        {menu && <button type="button" className="scrim" aria-label="Close channels" onClick={() => setMenu(false)} />}
        <main>
          <header className="bar"><button type="button" className="icon only-small" aria-label="Channels" onClick={() => setMenu(true)}><Menu size={20} /></button><Hash size={20} /><h2>{channel}</h2>{channel === 'krillion' && <button type="button" className={`icon ${panel ? 'on' : ''}`} aria-pressed={panel} aria-label="Chat and answers" onClick={() => setPanel(!panel)}><MessageSquare size={20} /></button>}</header>
          {channel === 'krillion' ? <div className="room-body">{app('room', r.number, { heading, onDiscuss: discuss })}</div> : (
            <>
              <Messages items={live.general} live={live} card={(n) => <div className="message-card">{app('card', n)}<button type="button" className="button" onClick={() => open(n)}>Open {naming.name.toLowerCase()}<ArrowRight size={15} /></button></div>} />
              <Composer hint="Message #general" send={(text) => post('say', { where: 'general', text, round: live.today })} />
            </>
          )}
        </main>
        {channel === 'krillion' && panel && (
          <aside aria-label="Chat and answers">
            <header className="bar"><div className="switch"><button type="button" aria-pressed={side === 'chat'} onClick={() => setSide('chat')}>Chat</button><button type="button" aria-pressed={side === 'answers'} onClick={() => setSide('answers')}>{r.answers ? <LockOpen size={15} /> : <Lock size={15} />}{chat.name}</button></div><button type="button" className="icon" aria-label="Close" onClick={() => setPanel(false)}><X size={20} /></button></header>
            {side === 'chat' ? <><Messages items={r.chat} live={live} />{r.chat.length === 0 && <p className="empty">Anyone can read this chat. Keep answers out of it.</p>}<Composer hint="Message #krillion" send={(text) => post('say', { where: 'chat', text, round: r.number })} /></>
              : r.answers ? (
                <>
                  <div className="who"><span className="members">{!r.closed && inside.map((m: any) => <Avatar key={m.id} id={m.id} name={m.name} />)}</span>{r.closed ? `This ${naming.name.toLowerCase()} has closed. Everyone can read it.` : `Only the ${inside.length} who have ${naming.name.toLowerCase()}d`}</div>
                  <Messages items={r.answers} live={live} />
                  <Composer hint={`Reply about ${title.toLowerCase()}`} about={about} clear={() => setAbout(null)} send={async (text) => { await post('say', { where: 'answers', text, round: r.number, about }); setAbout(null) }} />
                </>
              ) : <div className="sealed"><span><Lock size={24} /></span><h3>{chat.name} are sealed</h3><p>{others.length > 1 ? `${people(others)} are comparing answers. ` : ''}{chat.locked}</p></div>}
          </aside>
        )}
      {received && (
        <section className="received" aria-label="What this device received">
          <header><h2>What {as === 'you' ? 'your' : `${live.me.name}’s`} device received</h2><button type="button" className="icon" aria-label="Close" onClick={() => setReceived(null)}><X size={18} /></button></header>
          <p><b className={received.leaked.length ? 'bad' : 'good'}>{received.sealed} sealed answers and ids are on the server. {received.leaked.length} of them are in here.</b> This is everything the window knows, so it is also everything a changed app could find.</p>
          <pre tabIndex={0}>{JSON.stringify({ rounds: received.sent.rounds }, null, 2)}</pre>
        </section>
      )}
      </div>

      <TestRoom live={live} r={live.rounds.find((x: any) => x.number === live.today)} error={live.app.error || error} received={!!received} inspect={() => (received ? setReceived(null) : void inspect())} theme={theme} flip={() => setTheme(theme === 'dark' ? 'light' : 'dark')} />
    </div>
  )
}

/** Not part of Sideband: the controls for trying things out. */
function TestRoom({ live, r, error, received, inspect, theme, flip }: any) {
  const [problem, setProblem] = useState('')
  const act = (what: string, body = {}) => post(what, body).then(() => setProblem(''), (e) => setProblem(e.message))
  const waiting = live.members.filter((m: any) => m.id !== 'you' && !r.data.dives.who.some((w: any) => w.id === m.id))
  const url = (id: string) => `?as=${id}&theme=${theme}`
  return (
    <footer className="test-room" aria-label="Test room">
      <strong>Test room</strong><time>{live.date}, {live.clock}</time>
      <span className="group">See it as {live.members.map((m: any) => <a key={m.id} href={url(m.id)} aria-current={m.id === as ? 'page' : undefined} title={m.name}><Avatar id={m.id} name={m.name} />{m.id === 'you' ? 'You' : m.name}</a>)}</span>
      <span className="group">
        {waiting[0] && <button type="button" onClick={() => act('friend', { who: waiting[0].id })}>{waiting[0].name} dives</button>}
        <button type="button" disabled={!r.data.dives.who.some((w: any) => w.id === 'you')} onClick={() => act('undo', { who: 'you' })}>Take back my dive</button>
        <button type="button" onClick={() => act('time', { to: 'evening' })}>One minute to midnight</button>
        <button type="button" onClick={() => act('time', { to: 'tomorrow' })}>Next morning</button>
      </span>
      <span className="group end">
        <button type="button" aria-pressed={received} onClick={inspect}><Eye size={14} />What I received</button>
        <button type="button" onClick={flip}>{theme === 'dark' ? <Sun size={14} /> : <Moon size={14} />}{theme === 'dark' ? 'Light' : 'Dark'}</button>
        <button type="button" onClick={() => act('restart')}><RotateCcw size={14} />Start over</button>
        <button type="button" onClick={() => act('restart', { real: true })}>Use today’s real date</button>
      </span>
      {(error || problem) && <pre role="alert">{error ? `${error}\nThe last working version stays on screen.` : problem}</pre>}
    </footer>
  )
}

createRoot(document.getElementById('root')!).render(<StrictMode><Window /></StrictMode>)
