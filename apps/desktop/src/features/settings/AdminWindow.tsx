import { Activity, useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { ChevronDown, X } from 'lucide-react'
import { ServerMark } from '../../components/ServerIdentity'
import { showToast } from '../../components/toast-store'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import type { ServerView } from '../../lib/generated/ServerView'
import { serverName } from '../../lib/serverName'
import { AdminNotice } from './AdminNotice'
import { AdminMemory, AdminSection, useAdminDialog, type Status } from './adminSection'
import { AdminToolBody } from './AdminTools'
import { adminTools, type AdminTool } from './adminPermissions'
import { ConnectionStrip } from './ConnectionStrip'
import './admin-window.css'

type Props = {
  initial: AdminTool
  summary: ServerSummary
  view: ServerView
  /** Connected, and `view` belongs to this connection. */
  online: boolean
  /** The server was removed from this computer. */
  gone: boolean
  /** Another server is open behind this window. */
  elsewhere: boolean
  close: () => void
}
const groups: [string, AdminTool[]][] = [
  ['Community', ['server', 'welcome', 'channels', 'emoji']],
  ['Access', ['members', 'roles', 'invites']],
  ['Operations', ['storage', 'apps', 'webhooks', 'audit']],
]
const managed: Record<AdminTool, string> = {
  server: 'settings',
  welcome: 'the Welcome page',
  channels: 'channels',
  emoji: 'emoji',
  members: 'members',
  roles: 'roles',
  invites: 'invites',
  storage: 'storage',
  apps: 'apps',
  webhooks: 'webhooks',
  audit: 'the audit log',
}
type Visit = Partial<Record<AdminTool, Status>>
const clean = { dirty: false, busy: false }
const keys = (visit: Visit) => Object.keys(visit) as AdminTool[]
const list = new Intl.ListFormat('en')

export function AdminWindow({ initial, summary, view, online, gone, elsewhere, close }: Props) {
  const dialog = useAdminDialog()
  const heading = useRef<HTMLHeadingElement>(null)
  const nav = useRef<HTMLElement>(null)
  const focused = useRef<HTMLElement>(null)
  const [account] = useState(view.ownUserId)
  const [selected, setSelected] = useState(initial)
  const [visited, setVisited] = useState<Visit>({ [initial]: clean })
  const [memory, setMemory] = useState(() => new Map<string, unknown>())
  const [picker, setPicker] = useState(false)
  const [discard, setDiscard] = useState(false)
  const [retrying, setRetrying] = useState(false)
  const [wasOnline, setWasOnline] = useState(online)
  // Sections that were open when the connection came back, until each has
  // been read again. The first one to finish with edits says so for a while.
  const [returned, setReturned] = useState<AdminTool[]>([])
  const [restored, setRestored] = useState<AdminTool | null>(null)
  const [lost, setLost] = useState<AdminTool[]>([])
  const tools = adminTools(view)
  const active = tools.find(({ tool }) => tool === selected) ?? tools[0]
  const user = summary.stamp?.accountId ?? view.ownUserId
  const ended =
    account !== user || account !== view.ownUserId
      ? 'account'
      : elsewhere
        ? 'server'
        : !active || gone || (summary.status.kind === 'disconnected' && !retrying)
          ? 'access'
          : null
  const permitted = active && !ended
  if (online !== wasOnline) {
    setWasOnline(online)
    setRestored(null)
    setReturned(online ? keys(visited) : [])
    if (!online)
      setVisited(
        Object.fromEntries(
          keys(visited).map((key) => [key, { ...visited[key], busy: false, waiting: true }]),
        ),
      )
  }
  // Evict denied tools even when suspended. Regaining a permission must never
  // restore previous content, including private data and stale assignments.
  const revoked = keys(visited).filter((key) => !tools.some(({ tool }) => tool === key))
  if (permitted && (revoked.length || active.tool !== selected || !visited[selected])) {
    const next = { ...visited }
    for (const key of revoked) delete next[key]
    next[active.tool] ??= clean
    const discarded = revoked.filter((key) => visited[key]?.dirty)
    if (discarded.length) setLost([...lost, ...discarded])
    if (revoked.length) setMemory(new Map())
    setVisited(next)
    setSelected(active.tool)
    setPicker(false)
    setDiscard(false)
  }
  const here = visited[selected]
  if (online && wasOnline && here && !here.waiting && returned.includes(selected)) {
    setReturned(returned.filter((tool) => tool !== selected))
    if (here.dirty && !here.told) setRestored(selected)
  }
  const report = useCallback(
    (status: Status) => {
      setVisited((old) => {
        const last = old[selected]
        if (
          !last ||
          (last.dirty === status.dirty &&
            last.busy === status.busy &&
            last.secret === status.secret &&
            last.waiting === status.waiting &&
            last.told === status.told)
        )
          return old
        return { ...old, [selected]: status }
      })
    },
    [selected],
  )
  useLayoutEffect(() => {
    if (picker) nav.current?.querySelector<HTMLButtonElement>('[aria-current]')?.focus()
    else heading.current?.focus({ preventScroll: true })
  }, [picker, selected])
  // A control that is turned off while offline gives up the focus. Return it.
  const waiting = !online || !!here?.waiting
  useEffect(() => {
    if (waiting || document.activeElement !== document.body) return
    const target = focused.current
    if (target?.isConnected && target.getClientRects().length) target.focus({ preventScroll: true })
    if (document.activeElement === document.body) heading.current?.focus({ preventScroll: true })
  }, [waiting])
  useEffect(() => {
    if (!restored) return
    const timer = window.setTimeout(() => setRestored(null), 5000)
    return () => window.clearTimeout(timer)
  }, [restored])
  const name = serverName(summary)
  const edited = keys(visited).some((key) => visited[key]?.dirty)
  useLayoutEffect(() => {
    if (!ended) return
    if (edited)
      showToast(
        ended === 'access'
          ? `You can no longer manage ${name}. Your unsaved changes were discarded.`
          : `You switched ${ended}. Your unsaved changes to ${name} were discarded.`,
      )
    close()
  }, [ended, edited, name, close])

  if (!permitted) return null
  const dirty = tools.filter(({ tool }) => visited[tool]?.dirty)
  // An answer to a request sent before the connection dropped may never come.
  const busy = online && !!here?.busy
  const requestClose = () => {
    if (busy) return
    if (dirty.length) setDiscard(true)
    else close()
  }
  const choose = (tool: AdminTool) => {
    if (tool !== selected) {
      const next = { ...visited }
      // Invite codes and webhook URLs are visible only until leaving their section.
      if (next[selected]?.secret) delete next[selected]
      next[tool] ??= clean
      setVisited(next)
      setSelected(tool)
      setLost([])
    }
    setPicker(false)
  }
  return (
    <dialog
      className="admin-window"
      data-asks=""
      data-picker={picker}
      ref={dialog}
      aria-label={active.label}
      onFocus={(e) => {
        focused.current = e.target
      }}
      onCancel={(e) => {
        if (e.target !== e.currentTarget) return
        e.preventDefault()
        e.stopPropagation()
        if (picker) setPicker(false)
        else requestClose()
      }}
    >
      <header className="admin-title">
        <div className="admin-identity">
          <ServerMark
            key={summary.appearance?.revision}
            name={name}
            target={summary}
            hasPublicIcon={!!summary.appearance?.hasPublicIcon}
          />
          <div>
            <strong title={name}>{name}</strong>Server administration
          </div>
        </div>
        <h2 aria-label={active.label} ref={heading} tabIndex={-1}>
          <span>{active.label}</span>
          <button
            className="button secondary"
            aria-expanded={picker}
            disabled={busy}
            onClick={() => setPicker(!picker)}
          >
            {active.label}
            <ChevronDown size={16} aria-hidden="true" />
          </button>
        </h2>
        <button
          className="button secondary"
          disabled={busy}
          aria-label="Close"
          onClick={requestClose}
        >
          <X size={18} />
        </button>
      </header>
      <nav ref={nav} aria-label="Administration sections">
        {groups.map(([name, keys]) => {
          const visible = keys.flatMap((key) => tools.filter((item) => item.tool === key))
          return visible.length ? (
            <div key={name}>
              <h3>{name}</h3>
              {visible.map(({ tool, label, description }) => (
                <button
                  key={tool}
                  disabled={busy || (!online && !visited[tool])}
                  aria-current={selected === tool ? 'page' : undefined}
                  aria-description={
                    visited[tool]?.dirty ? 'Unsaved changes. ' + description : description
                  }
                  data-dirty={!!visited[tool]?.dirty}
                  onClick={() => choose(tool)}
                >
                  {label}
                </button>
              ))}
            </div>
          ) : null
        })}
        {picker && (
          <button className="button secondary" onClick={() => setPicker(false)}>
            Cancel
          </button>
        )}
      </nav>
      <div className="admin-body">
        {(!online || (restored === selected && here?.dirty && !here.told)) && (
          <ConnectionStrip
            summary={summary}
            dirty={!!here?.dirty}
            publish={selected === 'welcome'}
            restored={online}
            retrying={retrying}
            setRetrying={setRetrying}
          />
        )}
        {!!lost.length && (
          <AdminNotice
            title={`You can no longer manage ${list.format(lost.map((tool) => managed[tool]))} on ${name}.`}
            dismiss={() => {
              setLost([])
              heading.current?.focus({ preventScroll: true })
            }}
          >
            Your unsaved changes were discarded.
          </AdminNotice>
        )}
        {/* Activity retains local drafts and scroll positions while cleaning up
            subscriptions and restarting each section's reads on return. */}
        <AdminMemory value={memory}>
          <AdminSection value={report}>
            {tools.map(
              ({ tool }) =>
                visited[tool] && (
                  <Activity key={tool} mode={selected === tool ? 'visible' : 'hidden'}>
                    <AdminToolBody
                      tool={tool}
                      summary={summary}
                      view={view}
                      connected={online}
                      open={choose}
                      close={requestClose}
                    />
                  </Activity>
                ),
            )}
          </AdminSection>
        </AdminMemory>
      </div>
      {discard && (
        <DiscardEdits
          sections={dirty.map(({ label }) => label)}
          offline={!online}
          cancel={() => setDiscard(false)}
          discard={close}
        />
      )}
    </dialog>
  )
}

function DiscardEdits({
  sections,
  offline,
  cancel,
  discard,
}: {
  sections: string[]
  offline: boolean
  cancel: () => void
  discard: () => void
}) {
  const dialog = useAdminDialog()
  useLayoutEffect(() => {
    dialog.current?.querySelector('button')?.focus()
  }, [dialog])
  return (
    <dialog
      ref={dialog}
      aria-labelledby="discard-admin-title"
      className="admin-discard"
      onCancel={(e) => {
        e.preventDefault()
        e.stopPropagation()
        cancel()
      }}
    >
      <h2 id="discard-admin-title">Discard your changes?</h2>
      <p>
        {offline && 'You’re offline, so nothing can be saved yet. '}
        Closing this window will discard unsaved changes in {list.format(sections)}.
      </p>
      <div>
        <button className="button secondary" onClick={cancel}>
          Cancel
        </button>
        <button
          className="button primary"
          onClick={() => {
            dialog.current?.close()
            discard()
          }}
        >
          Discard changes
        </button>
      </div>
    </dialog>
  )
}
