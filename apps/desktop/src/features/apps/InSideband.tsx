/* PROOF OF CONCEPT, never merged. Apps in the sidebar and in chat. */
/* eslint-disable */
import { Plus } from 'lucide-react'
import { Component, useEffect, useState, type ReactNode } from 'react'
import type { BridgeAttachment } from '../../lib/generated/BridgeAttachment'
import { fileSize } from '../chat/attachments'
import { FileCard } from '../chat/FileDownload'
import { change, keepFile, listenForProjects, lookAt, openFile, openPage, refreshApps, said, useApps, type Info, type Look } from './api'
import { Icon } from './AppPage'
import { AppView } from './AppView'
import { InstallDialog, remix } from './install'
import './apps.css'

const none: never[] = []
/** A broken app must never take Sideband down with it. */
export class Guard extends Component<{ children: ReactNode; quiet?: boolean }, { broke: boolean }> {
  state = { broke: false }
  static getDerivedStateFromError() { return { broke: true } }
  render() { return this.state.broke ? (this.props.quiet ? null : <p className="sb-loading" role="alert">This app can’t be shown.</p>) : this.props.children }
}

export function SidebarApps({ server, selected, connected, open }: { server: string; selected?: string; connected: boolean; open: (page: string) => void }) {
  const installed = useApps((s) => s.installed[server]) ?? none, projects = useApps((s) => s.projects), files = useApps((s) => s.files)
  useEffect(listenForProjects, [])
  useEffect(() => { if (connected) void refreshApps(server) }, [server, connected])
  const trying = selected?.startsWith('try:') ? files[selected.slice(4)] : undefined
  const row = (page: string, icon: string, name: string, more?: ReactNode, state?: string) => (
    <div key={page} className="sb-sidebar-app" data-selected={selected === page || undefined}>
      <button className={`live-channel ${selected === page ? 'selected' : ''}`} aria-current={selected === page ? 'page' : undefined} onClick={() => open(page)}><Icon of={icon} size={16} /> <span>{name}</span>{state && <small data-state={state}>{state}</small>}</button>
      {more}
    </div>
  )
  return (
    <>
      <h3 className="channels-label">Apps</h3>
      {installed.map((a) => row(`app:${a.id}`, a.manifest.icon, a.manifest.name, a.manifest.views.includes('line') && files[a.hash] && (
        <Guard quiet key={a.hash}><AppView server={server} scope={`${server}/${a.id}`} hash={a.hash} view="line" look={a.look} change={(c) => change(server, a.id, c)} /></Guard>
      )))}
      <button className={`live-channel sb-add-app ${selected?.startsWith('make:') ? 'selected' : ''}`} onClick={() => open('make:')}><Plus size={16} aria-hidden="true" /> Make an app</button>
      {(projects.length > 0 || trying) && <h3 className="channels-label">Making</h3>}
      {projects.map((p) => row(p.room, p.info?.manifest.icon ?? '', p.info?.manifest.name ?? p.name, null, p.error ? 'Error' : p.problems?.length ? 'Check' : 'Live'))}
      {trying && row(selected!, trying.manifest.icon, trying.manifest.name, null, 'Trying')}
    </>
  )
}

// ---------- An app file in a message
export const isAppFile = (file: BridgeAttachment) => !file.removal && /\.sideband$/i.test(file.filename) && file.size <= 4 * 1024 * 1024
export function AppFile({ server, file }: { server: string; file: BridgeAttachment }) {
  const [info, setInfo] = useState<Info>(), [problem, setProblem] = useState(''), [asking, setAsking] = useState(false), [note, setNote] = useState('')
  const here = useApps((s) => s.installed[server]?.find((a) => a.id === info?.id))
  useEffect(() => {
    let live = true
    openFile({ from: 'chat', server, attachment: file.id, filename: file.filename }).then((i) => { if (live) setInfo(keepFile(i)) }, (e) => { if (live) setProblem(said(e)) })
    return () => { live = false }
  }, [server, file.id])
  if (problem) return <div><FileCard server={server} file={file} /><p className="sb-bad">{problem}</p></div>
  if (!info) return <div className="sb-file"><Icon of="" size={30} /><div><strong>{file.filename}</strong><small>{fileSize(file.size)}</small></div></div>
  const { manifest: m } = info, same = here?.hash === info.hash
  return (
    <div className="sb-file" role="group" aria-label={`${m.name}, an app`}>
      <Icon of={m.icon} size={34} />
      <div><strong>{m.name}</strong><span>{m.about}</span><small>{`App · version ${m.version}${m.author ? ` by ${m.author}` : ''}${same ? ' · Installed here' : here ? ' · Another version is installed' : ''}`}</small>{note && <small role="status">{note}</small>}</div>
      <div className="sb-file-does">
        <button onClick={() => openPage(server, `try:${info.hash}`)}>Try it</button>
        {same ? <button onClick={() => openPage(server, `app:${info.id}`)}>Open</button> : <button onClick={() => setAsking(true)}>{here ? 'Update…' : 'Install…'}</button>}
        {info.source.length > 0 && <button onClick={() => void remix(info.hash).then((command) => setNote(`Yours to change now. Run: ${command}`), (e) => setNote(said(e)))}>Remix</button>}
      </div>
      {asking && <InstallDialog server={server} info={info} close={() => setAsking(false)} />}
    </div>
  )
}

// ---------- A card an app put in a message
const MARK = /\n?\[\[app:([0-9a-f]{16})\/(-?\d{1,9})\]\]$/
export function cardIn(content: string, fromApp: boolean) {
  const found = fromApp ? MARK.exec(content) : null
  return found ? { text: content.slice(0, found.index), app: found[1]!, round: Number(found[2]) } : null
}
export function AppCard({ server, app: id, round }: { server: string; app: string; round: number }) {
  const app = useApps((s) => s.installed[server]?.find((a) => a.id === id)), file = useApps((s) => (app ? s.files[app.hash] : undefined)), turn = useApps((s) => s.turns[`${server}/${id}`])
  const [look, setLook] = useState<Look>()
  useEffect(() => { let live = true; if (app) lookAt(server, id, round).then((l) => { if (live) setLook(l) }, () => {}); return () => { live = false } }, [server, id, round, turn, !!app])
  if (!app) return <p className="sb-note">This app isn’t installed here any more.</p>
  return (
    <div className="sb-chat-card">
      {file && look && <Guard><AppView server={server} scope={`${server}/${id}`} hash={app.hash} view="card" look={look} change={async (c) => { setLook(await change(server, id, c, round)) }} /></Guard>}
      {app.manifest.views.includes('room') && <button className="button secondary" onClick={() => openPage(server, `app:${id}`)}>Open {app.manifest.name}</button>}
    </div>
  )
}
