/* PROOF OF CONCEPT, never merged. Installing, posting and remixing. */
/* eslint-disable */
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { sendMessage } from '../../lib/api'
import { invokeBridge } from '../../lib/tauri'
import { transferFile } from '../chat/attachments'
import { useVoiceStore } from '../voice/store'
import { openPage, refreshApps, said, useApps, type Info } from './api'

function Dialog({ title, close, children }: { title: string; close: () => void; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => { const d = ref.current!; d.showModal(); return () => d.close() }, [])
  return <dialog ref={ref} className="sb-dialog" aria-label={title} onCancel={(e) => { e.preventDefault(); close() }}><h2>{title}</h2>{children}</dialog>
}
const none: never[] = []
function useTextChannels(server: string) {
  const channels = useVoiceStore((s) => s.views[server]?.channels) ?? none
  return channels.filter((c) => c.kind === 2)
}
const mark = (key: string) => key.replace(/[^a-z0-9]/gi, '').slice(0, 8).toLowerCase().replace(/(.{4})/, '$1 ')

export function InstallDialog({ server, info, close }: { server: string; info: Info; close: () => void }) {
  const channels = useTextChannels(server), old = useApps((s) => s.installed[server]?.find((a) => a.id === info.id)), manages = useVoiceStore((s) => s.views[server]?.canManageServer)
  const [channel, setChannel] = useState(old?.channel ?? ''), [busy, setBusy] = useState(false), [error, setError] = useState('')
  const { manifest: m } = info, same = old?.hash === info.hash, moved = same && channel !== (old?.channel ?? ''), fresh = info.asks.filter((a) => !old?.asks.includes(a))
  async function go() {
    setBusy(true); setError('')
    try {
      const { id } = await invokeBridge<{ id: string }>('apps_install', { server, hash: info.hash, channel: m.posts ? channel : null })
      await refreshApps(server); close(); openPage(server, `app:${id}`)
    } catch (e) { setError(said(e)); setBusy(false) }
  }
  return (
    <Dialog title={`${m.icon} ${same ? '' : old ? 'Update ' : 'Install '}${m.name}`} close={close}>
      {m.about && <p>{m.about}</p>}
      <p className="sb-note">{`Version ${m.version}${m.author ? ` by ${m.author}` : ''} · signed by ${mark(info.key)} · ${Math.ceil(info.size / 1024)} KB`}</p>
      <h3>{old && !same && fresh.length ? 'This version also wants to' : 'It can'}</h3>
      <ul>{(old && !same && fresh.length ? fresh : info.asks).map((a) => <li key={a}>{a}</li>)}{!info.asks.length && <li>Show things to members. It keeps nothing.</li>}</ul>
      <h3>It can’t</h3>
      <p>Read your messages, files or voice, use the internet, or see anything outside itself.</p>
      {m.posts && <label>Where may it write?<select value={channel} disabled={!manages} onChange={(e) => setChannel(e.target.value)}><option value="" disabled>Choose a channel…</option>{channels.map((c) => <option key={c.id} value={c.id}>#{c.name}</option>)}</select></label>}
      {old && !same && <p className="sb-note">What it has kept stays. You can go back to the version before.</p>}
      {error && <p className="sb-bad" role="alert">{error}</p>}
      <footer>
        <button className="button secondary" onClick={close}>{same && !moved ? 'Close' : 'Cancel'}</button>
        {(!same || moved) && <button className="button primary" disabled={busy || !manages || (m.posts && !channel)} title={manages ? undefined : 'You need Manage server for this.'} onClick={() => void go()}>{busy ? 'Working…' : same ? 'Save' : old ? 'Update for everyone' : 'Install for everyone'}</button>}
      </footer>
      {!manages && !same && <p className="sb-note">Only someone who can manage this server can install apps.</p>}
    </Dialog>
  )
}
export function RemoveDialog({ name, remove, close }: { name: string; remove: () => Promise<unknown>; close: () => void }) {
  const [busy, setBusy] = useState(false), [error, setError] = useState('')
  return (
    <Dialog title={`Remove ${name}`} close={close}>
      <p>It goes away for everyone, with everything it has kept. This can’t be undone.</p>
      {error && <p className="sb-bad" role="alert">{error}</p>}
      <footer>
        <button className="button secondary" onClick={close}>Cancel</button>
        <button className="button primary danger" disabled={busy} onClick={() => { setBusy(true); remove().catch((e) => { setError(said(e)); setBusy(false) }) }}>Remove for everyone</button>
      </footer>
    </Dialog>
  )
}
export function PostDialog({ server, info, close }: { server: string; info: Info; close: () => void }) {
  const channels = useTextChannels(server), [channel, setChannel] = useState(channels[0]?.id ?? ''), [busy, setBusy] = useState(false), [error, setError] = useState('')
  async function go() {
    setBusy(true); setError('')
    try {
      const filename = `${info.manifest.name.replace(/[^\p{L}\p{N} _-]/gu, '').trim() || 'app'}.sideband`
      const id = await transferFile({ transfer: crypto.randomUUID(), server, channel, filename, data: await invokeBridge<string>('apps_bytes', { hash: info.hash }), save: false })
      await sendMessage({ serverId: server, channelId: channel, content: '', replyTo: null, attachmentIds: [id], nonce: crypto.randomUUID() })
      close(); openPage(server, channel)
    } catch (e) { setError(said(e)); setBusy(false) }
  }
  return (
    <Dialog title={`Post ${info.manifest.name}`} close={close}>
      <p>Everyone in the channel can try it on their own, and see and remix its source.</p>
      <label>Channel<select value={channel} onChange={(e) => setChannel(e.target.value)}>{channels.map((c) => <option key={c.id} value={c.id}>#{c.name}</option>)}</select></label>
      {error && <p className="sb-bad" role="alert">{error}</p>}
      <footer><button className="button secondary" onClick={close}>Cancel</button><button className="button primary" disabled={busy || !channel} onClick={() => void go()}>{busy ? 'Posting…' : 'Post'}</button></footer>
    </Dialog>
  )
}
export const remix = (hash: string) => invokeBridge<string>('apps_remix', { hash })
