/* PROOF OF CONCEPT, never merged. The middle of the window when an app is open. */
/* eslint-disable */
import { ChevronLeft, ChevronRight, Copy, Eye, FlaskConical, Moon, RotateCcw, Send, Sunrise, Timer, Users } from 'lucide-react'
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { ActionMenu } from '../../components/ActionMenu'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import { change, lookAt, openPage, request, said, testRoom, useApps, type Info, type Installed, type Look, type RoomState } from './api'
import { AppView } from './AppView'
import { runCommand } from './commands'
import { InstallDialog, PostDialog, RemoveDialog, remix } from './install'
import './apps.css'

export function AppPage({ server, page, toggle }: { server: string; page: string; toggle: ReactNode }) {
  const [kind, id] = [page.slice(0, page.indexOf(':')), page.slice(page.indexOf(':') + 1)]
  const app = useApps((s) => s.installed[server]?.find((a) => a.id === id))
  if (kind === 'app') return app ? <Room key={page} server={server} app={app} toggle={toggle} /> : <Empty toggle={toggle} title="App">This app isn’t installed here any more.</Empty>
  if (kind === 'make') return <Make toggle={toggle} />
  return <Test key={page} server={server} page={page} toggle={toggle} />
}
// Set by run.mjs, so the commands shown work from anywhere.
const KIT: string = import.meta.env.VITE_SIDEBAND_APPS ?? 'experiments/sideband-apps'
const Empty = ({ toggle, title, children }: { toggle: ReactNode; title: string; children: ReactNode }) => <><header className="room-toolbar conversation-toolbar">{toggle}<div className="conversation-title"><h1>{title}</h1></div></header><div className="sb-empty"><p>{children}</p></div></>
export const Icon = ({ of, size = 20 }: { of: string; size?: number }) => <span className="sb-icon" aria-hidden="true" style={{ fontSize: size }}>{Array.from(of).slice(0, 4).join('') || '🧩'}</span>

// ---------- An installed app
function Room({ server, app, toggle }: { server: string; app: Installed; toggle: ReactNode }) {
  const file = useApps((s) => s.files[app.hash]), turn = useApps((s) => s.turns[`${server}/${app.id}`])
  const [round, setRound] = useState<number>(), [past, setPast] = useState<Look>(), [problem, setProblem] = useState(''), [asking, setAsking] = useState(false), [removing, setRemoving] = useState(false)
  useEffect(() => {
    if (round === undefined) { setPast(undefined); return }
    let live = true
    lookAt(server, app.id, round).then((l) => { if (live) setPast(l) }, (e) => { if (live) setProblem(said(e)) })
    return () => { live = false }
  }, [round, turn])
  const look = round === undefined ? app.look : past, rounds = app.look.rounds.map((r) => r.number), now = round ?? app.look.round.number
  const older = rounds.filter((r) => r < now)[0], newer = rounds.filter((r) => r > now).at(-1)
  const go = (r?: number) => setRound(r === app.look.round.today ? undefined : r)
  const act = (f: () => Promise<unknown>) => () => { setProblem(''); void f().catch((e) => setProblem(said(e))) }
  return (
    <>
      <header className="room-toolbar conversation-toolbar">
        {toggle}
        <div className="conversation-title"><h1><Icon of={app.manifest.icon} /><span>{app.manifest.name}</span></h1></div>
        {app.manifest.round && (
          <div className="sb-rounds">
            <button className="icon-button" aria-label="Earlier" disabled={older === undefined} onClick={() => go(older)}><ChevronLeft size={18} /></button>
            <span>{look?.round.name}</span>
            <button className="icon-button" aria-label="Later" disabled={newer === undefined} onClick={() => go(newer)}><ChevronRight size={18} /></button>
          </div>
        )}
        <ActionMenu className="icon-button" label={`${app.manifest.name} menu`} actions={[
          { label: 'About this app', onSelect: () => setAsking(true) },
          { label: 'Remix this app', hidden: !file?.source.length, onSelect: act(async () => { setProblem(`Yours to change now. Run: ${await remix(app.hash)}`) }) },
          { label: 'Go back to the version before', divider: true, hidden: !app.manages || !app.hasPrevious, onSelect: act(() => request(server, 'POST', [app.id, 'back'])) },
          { label: 'Remove from this server', hidden: !app.manages, onSelect: () => setRemoving(true) },
        ]}>⋯</ActionMenu>
      </header>
      {problem && <button className="sb-notice" onClick={() => setProblem('')}><span role="status">{problem}</span></button>}
      <div className="sb-room-space">
        {!file || !look ? <p className="sb-loading" role="status">Opening…</p>
          : !app.manifest.views.includes('room') ? <NoRoom manifest={app.manifest} />
          : <AppView server={server} scope={`${server}/${app.id}`} hash={app.hash} view="room" look={look} change={(changes) => change(server, app.id, changes, round).then((l) => { if (round !== undefined) setPast(l) })} />}
      </div>
      {removing && <RemoveDialog name={app.manifest.name} close={() => setRemoving(false)} remove={async () => { await request(server, 'DELETE', [app.id]); openPage(server, '') }} />}
      {asking && file && <InstallDialog server={server} info={file} close={() => setAsking(false)} />}
    </>
  )
}
const NoRoom = ({ manifest }: { manifest: Info['manifest'] }) => {
  const all = Object.entries(manifest.commands)
  return <div className="sb-empty"><Icon of={manifest.icon} size={48} /><h2>{manifest.name}</h2><p>{manifest.about}</p>{all.map(([name, c]) => <p key={name}><code>/{name}{c.takes && ` ${c.takes}`}</code> {c.about}</p>)}</div>
}

// ---------- The test room
function Test({ server, page, toggle }: { server: string; page: string; toggle: ReactNode }) {
  const project = useApps((s) => s.projects.find((p) => p.room === page)), files = useApps((s) => s.files)
  const info = project ? project.info : files[page.slice(4)]
  const [room, setRoom] = useState<RoomState>(), [error, setError] = useState(''), [as, setAs] = useState('you'), [many, setMany] = useState(false), [side, setSide] = useState(true), [round, setRound] = useState<number>()
  const [asking, setAsking] = useState(false), [posting, setPosting] = useState(false), [broke, setBroke] = useState(''), turns = useRef(0)
  const kept = useRef(info); if (info) kept.current = info
  const app = info ?? kept.current // keep showing the last one that worked
  async function act(what: object, at = round) {
    const mine = ++turns.current
    try { const r = await testRoom(page, what, at); if (mine === turns.current) { setRoom(r); setError(r.note ?? '') } return r } catch (e) { if ((what as any).do !== 'change') setError(said(e)); throw e }
  }
  const quiet = (what: object) => void act(what).catch(() => {})
  useEffect(() => { if (app) { setBroke(''); quiet({ do: 'open', hash: app.hash }) } }, [app?.hash])
  // Its clock runs too.
  useEffect(() => { const t = setInterval(() => { if (room) quiet({ do: 'look' }) }, 5000); return () => clearInterval(t) }, [!!room, round])
  useEffect(() => { if (room) quiet({ do: 'look' }) }, [round])

  const problems = [project?.error, broke, ...(project?.problems ?? [])].filter(Boolean) as string[]
  const title = app?.manifest.name ?? project?.name ?? 'Test'
  const bar = (
    <header className="room-toolbar conversation-toolbar">
      {toggle}
      <div className="conversation-title"><h1><Icon of={app?.manifest.icon ?? ''} /><span>{title}</span><small>{project ? 'Being made on this computer' : 'Trying it out'}</small></h1></div>
      {app && <><button className="button secondary" onClick={() => setPosting(true)}>Post in a channel</button><button className="button primary" onClick={() => setAsking(true)}>Install…</button></>}
    </header>
  )
  if (!app || !room) return <>{bar}<Problems of={problems} />{!problems.length && <div className="sb-empty"><p role="status">{error || (project || app ? 'Opening…' : 'This app isn’t being made any more. Start its dev command again.')}</p></div>}</>
  const ahead = Math.round((room.now - Date.now()) / 1000) * 1000, look = room.looks[as]!, proof = room.proof[as]!, shown = many ? room.members : room.members.filter((m) => m.id === as)
  const does = (by: string) => (changes: any[]) => act({ do: 'change', by, changes })
  const view = (member: string, what: 'line' | 'card' | 'room', at = room.looks[member]!) => <AppView key={`${member}/${what}`} server="" scope={`test/${page}/${member}`} hash={room.hash} view={what} look={at} change={does(member)} ahead={ahead} map={project?.map} broke={setBroke} />
  const clock = new Date(room.now)
  return (
    <>
      {bar}
      <div className="sb-test-bar">
        <FlaskConical size={16} aria-hidden="true" /><strong>Test room</strong>
        <div className="sb-group" role="group" aria-label="Be someone">
          {room.members.map((m) => <button key={m.id} aria-pressed={!many && as === m.id} onClick={() => { setAs(m.id); setMany(false) }}><ParticipantAvatar server="" user={m.id} name={m.name} />{m.name}</button>)}
          <button aria-pressed={many} onClick={() => setMany(!many)}><Users size={14} />Side by side</button>
        </div>
        <div className="sb-group" role="group" aria-label="Clock">
          <time>{clock.toLocaleString([], { weekday: 'short', hour: '2-digit', minute: '2-digit' })}</time>
          <button title="An hour later" onClick={() => quiet({ do: 'later', minutes: 60 })}><Timer size={14} />+1 h</button>
          <button title="A minute to midnight" onClick={() => quiet({ do: 'night', next: false })}><Moon size={14} /></button>
          <button title="The next morning" onClick={() => { setRound(undefined); quiet({ do: 'night', next: true }) }}><Sunrise size={14} /></button>
        </div>
        {look.rounds.length > 1 && <select aria-label="Round" value={round ?? look.round.today} onChange={(e) => setRound(Number(e.target.value) === look.round.today ? undefined : Number(e.target.value))}>{look.rounds.map((r) => <option key={r.number} value={r.number}>{r.name}</option>)}</select>}
        <button title="Start over with no data" onClick={() => { setRound(undefined); quiet({ do: 'restart' }) }}><RotateCcw size={14} />Start over</button>
        <button className="sb-push" aria-pressed={side} onClick={() => setSide(!side)}><Eye size={14} />What they get</button>
      </div>
      <Problems of={problems} />
      {error && <button className="sb-notice" onClick={() => setError('')}><span role="status">{error}</span></button>}
      <div className="sb-test">
        <div className="sb-panes" data-many={many || undefined}>
          {shown.map((m) => <section key={m.id} aria-label={m.name}>{many && <h2>{m.name}</h2>}<div className="sb-room-space">{room.manifest.views.includes('room') ? view(m.id, 'room') : <NoRoom manifest={room.manifest} />}</div></section>)}
        </div>
        {side && (
          <aside className="sb-side" aria-label="Elsewhere in Sideband">
            <h2>In the sidebar</h2>
            <div className="sb-sidebar-app"><span><Icon of={room.manifest.icon} size={16} />{room.manifest.name}</span>{room.manifest.views.includes('line') && view(as, 'line')}</div>
            <h2>In chat</h2>
            <TestChat room={room} who={look.me.name} page={page} as={as} ahead={ahead} act={(changes) => does(as)(changes)} card={(r) => room.manifest.views.includes('card') && <TestCard room={page} round={r} turn={room} view={(l) => view(as, 'card', l)} as={as} />} />
            <h2>What {as === 'you' ? 'you get' : `${look.me.name} gets`}</h2>
            <p className={proof.leaked ? 'sb-bad' : 'sb-fine'}>{proof.leaked ? `${proof.leaked} hidden things were sent!` : proof.sealed ? `${proof.sealed} hidden ${proof.sealed === 1 ? 'thing' : 'things'}. None of it was sent.` : 'Nothing is hidden from them now.'} <small>{proof.bytes.toLocaleString()} bytes</small></p>
            <pre tabIndex={0}>{JSON.stringify(look.data, null, 1)}</pre>
          </aside>
        )}
      </div>
      {asking && <InstallDialog server={server} info={app} close={() => setAsking(false)} />}
      {posting && <PostDialog server={server} info={app} close={() => setPosting(false)} />}
    </>
  )
}
function Problems({ of }: { of: string[] }) {
  return of.length ? <div className="sb-problems" role="alert">{of.slice(0, 5).map((p, i) => <code key={i}>{p}</code>)}{of.length > 5 && <span>and {of.length - 5} more</span>}</div> : null
}
/** A card in chat shows its own round, also after a new one starts. */
function TestCard({ room, round, turn, as, view }: { room: string; round: number; turn: RoomState; as: string; view: (l: Look) => ReactNode }) {
  const [look, setLook] = useState<Look>(), same = turn.looks[as]!.round.number === round
  useEffect(() => { if (same) return; let live = true; void testRoom(room, { do: 'look' }, round).then((r) => { if (live) setLook(r.looks[as]) }); return () => { live = false } }, [turn, round, as, same])
  const now = same ? turn.looks[as] : look
  return now ? <div className="sb-chat-card">{view(now)}</div> : null
}
function TestChat({ room, who, page, as, ahead, act, card }: { room: RoomState; who: string; page: string; as: string; ahead: number; act: (changes: any[]) => Promise<unknown>; card: (round: number) => ReactNode }) {
  const [text, setText] = useState(''), [answer, setAnswer] = useState(''), commands = Object.entries(room.manifest.commands), end = useRef<HTMLDivElement>(null)
  useEffect(() => { end.current?.scrollIntoView({ block: 'nearest' }) }, [room.said.length])
  return (
    <div className="sb-test-chat">
      {!room.said.length && <p className="sb-note">{room.manifest.posts || commands.length ? 'What the app writes shows up here.' : 'This app doesn’t write in chat.'}</p>}
      {room.said.slice(-6).map((m, i) => <article key={`${m.at}${i}`}><strong>{room.manifest.name}</strong><time>{new Date(m.at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</time>{m.text && <p>{m.text}</p>}{m.card !== null && card(m.card)}</article>)}
      <div ref={end} />
      {commands.length > 0 && (
        <form onSubmit={(e) => { e.preventDefault(); setAnswer(''); void runCommand({ scope: `test/${page}/${as}`, hash: room.hash, look: room.looks[as]!, text, ahead, known: Object.keys(room.manifest.commands), act }).then((r) => { if (r) setText(''); else setAnswer('No such command.') }, (x) => setAnswer(said(x))) }}>
          <input aria-label={`Write as ${who}`} placeholder={`/${commands[0]![0]} ${commands[0]![1].takes}`} value={text} onChange={(e) => setText(e.target.value)} /><button className="icon-button" aria-label="Send"><Send size={15} /></button>
        </form>
      )}
      {answer && <p className="sb-bad">{answer}</p>}
    </div>
  )
}

// ---------- How to start
function Make({ toggle }: { toggle: ReactNode }) {
  const cli = `node ${KIT.includes(' ') ? `"${KIT}/sideband.mjs"` : `${KIT}/sideband.mjs`}`
  const step = (text: string, command?: string) => <li><p>{text}</p>{command && <div className="sb-command"><code>{command}</code><button className="icon-button" aria-label="Copy" onClick={() => void navigator.clipboard.writeText(command)}><Copy size={15} /></button></div>}</li>
  return (
    <>
      <header className="room-toolbar conversation-toolbar">{toggle}<div className="conversation-title"><h1><span>Make an app</span></h1></div></header>
      <div className="sb-make">
        <ol>
          {step('In a terminal, in any folder:', `${cli} new my-app`)}
          {step('Then show it here. It’s under “Making” for as long as this runs. Open it to test it with pretend friends.', `${cli} dev my-app`)}
          {step('Change app.tsx in the folder it names and save. It updates here at once. An AI agent can do it for you: point it at AGENTS.md in that folder.')}
          {step('Happy with it? Press Install, or post it in a channel for others to try.')}
        </ol>
        <p className="sb-note">Rather start from something finished? Add <code>--from doodle</code>, <code>--from krillion</code> or <code>--from roll</code> to the first one.</p>
      </div>
    </>
  )
}
