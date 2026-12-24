import { Activity, useCallback, useLayoutEffect, useRef, useState } from 'react'
import { ChevronDown, X } from 'lucide-react'
import { ServerMark } from '../../components/ServerIdentity'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import type { ServerView } from '../../lib/generated/ServerView'
import { serverName } from '../../lib/serverName'
import { AdminMemory, AdminSection, useAdminDialog, type Status } from './adminSection'
import { AdminToolBody } from './AdminTools'
import { adminTools, type AdminTool } from './adminPermissions'
import './admin-window.css'

type Props = {
  initial: AdminTool
  summary: ServerSummary
  view: ServerView
  close: () => void
}
const groups: [string, AdminTool[]][] = [
  ['Community', ['server', 'welcome', 'channels', 'emoji']],
  ['Access', ['members', 'roles', 'invites']],
  ['Operations', ['storage', 'webhooks', 'audit']],
]
type Visit = Partial<Record<AdminTool, Status>>
const clean = { dirty: false, busy: false }

export function AdminWindow({ initial, summary, view, close }: Props) {
  const dialog = useAdminDialog()
  const heading = useRef<HTMLHeadingElement>(null)
  const nav = useRef<HTMLElement>(null)
  const [account] = useState({ server: summary.id, user: view.ownUserId })
  const [selected, setSelected] = useState(initial)
  const [visited, setVisited] = useState<Visit>({ [initial]: clean })
  const [memory] = useState(() => new Map<string, unknown>())
  const [picker, setPicker] = useState(false)
  const [discard, setDiscard] = useState(false)
  const tools = adminTools(view)
  const active = tools.find(({ tool }) => tool === selected) ?? tools[0]
  const permitted = active && account.server === summary.id && account.user === view.ownUserId
  const connected = summary.status.kind === 'connected'
  // Evict denied tools even when suspended. Regaining a permission must never
  // restore previous content, including private data and stale assignments.
  const revoked = (Object.keys(visited) as AdminTool[]).filter(
    (key) => !tools.some(({ tool }) => tool === key),
  )
  // A lost connection invalidates outstanding writes and single-use
  // credentials. Re-open the permitted section from a fresh snapshot.
  if (!connected && visited[selected]) {
    setVisited({})
    setPicker(false)
    setDiscard(false)
  }
  if (
    permitted &&
    connected &&
    (revoked.length || active.tool !== selected || !visited[selected])
  ) {
    const next = { ...visited }
    for (const key of revoked) delete next[key]
    next[active.tool] ??= clean
    setVisited(next)
    setSelected(active.tool)
    setPicker(false)
    setDiscard(false)
  }
  const report = useCallback(
    (status: Status) => {
      setVisited((old) => {
        const last = old[selected]
        if (
          !last ||
          (last.dirty === status.dirty &&
            last.busy === status.busy &&
            last.secret === status.secret)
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
  }, [picker, selected, connected])
  useLayoutEffect(() => {
    if (!permitted) close()
  }, [permitted, close])

  if (!permitted) return null
  const dirty = tools.filter(({ tool }) => visited[tool]?.dirty)
  const busy = !!visited[selected]?.busy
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
    }
    setPicker(false)
  }
  const name = serverName(summary)
  return (
    <dialog
      className="admin-window"
      data-picker={picker}
      ref={dialog}
      aria-label={active.label}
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
            disabled={busy || !connected}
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
                  disabled={busy || !connected}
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
        {!connected && <p role="status">Reconnect to manage this server.</p>}
        {/* Activity retains local drafts and scroll positions while cleaning up
            subscriptions and restarting each section's reads on return. */}
        <AdminMemory value={memory}>
          <AdminSection value={report}>
            {tools.map(
              ({ tool }) =>
                visited[tool] && (
                  <Activity key={tool} mode={selected === tool ? 'visible' : 'hidden'}>
                    <AdminToolBody tool={tool} summary={summary} view={view} close={requestClose} />
                  </Activity>
                ),
            )}
          </AdminSection>
        </AdminMemory>
      </div>
      {discard && (
        <DiscardEdits
          sections={dirty.map(({ label }) => label)}
          cancel={() => setDiscard(false)}
          discard={close}
        />
      )}
    </dialog>
  )
}

function DiscardEdits({
  sections,
  cancel,
  discard,
}: {
  sections: string[]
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
        Closing this window will discard unsaved changes in{' '}
        {new Intl.ListFormat('en').format(sections)}.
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
