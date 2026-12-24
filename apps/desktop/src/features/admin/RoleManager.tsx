import { ChevronLeft } from 'lucide-react'
import {
  useCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from 'react'
import type { ServerView } from '../../lib/generated/ServerView'
import type { RoleSnapshot } from '../../lib/generated/RoleSnapshot'
import type { RoleAction } from '../../lib/generated/RoleAction'
import type { AdminRole } from '../../lib/generated/AdminRole'
import { errorText } from '../chat/api'
import { refreshVoice } from '../voice/store'
import {
  roleSnapshot,
  roleAction,
  modMask,
  channelName,
  memberName,
  withCurrentNames,
  roleOutcome,
  roleOverrides,
  type Editor,
  type Override,
} from './roles'
import { interruption, useWaiting, useWrite } from './useWrite'
import { useAdminChanges } from './useAdminChanges'
import { RoleEditor } from './RoleEditor'
import { MemberRoles } from './MemberRoles'
import { ChannelOverrides } from './ChannelOverrides'
import { AdminSurface } from '../settings/AdminSurface'
import { useAdminDialog } from '../settings/adminSection'
import { ModReview } from './RoleAccess'
import { RoleList, type Mode, type Tab } from './RoleList'
import './admin.css'
import './role-levels.css'

type Props = { server: string; view: ServerView; connected: boolean; close: () => void }
const introduction = {
  Members: ['Select a member', 'Assign roles or check what someone can do in a channel.'],
  Roles: [
    'Select a role',
    'Review permissions and see who has this role. Drag a role to change its rank.',
  ],
  Channels: ['Select a channel', 'Review where a role has different permissions in this channel.'],
}
export function RoleManager(props: Props) {
  return (
    <RolePanel
      key={[
        props.server,
        props.view.ownUserId,
        props.view.canManageRoles,
        props.view.canManageChannels,
      ].join(':')}
      {...props}
    />
  )
}

function RolePanel({ server, view, connected, close }: Props) {
  const generation = useRef(0)
  const [snapshot, setSnapshot] = useState<RoleSnapshot>()
  const data = useMemo(
    () => snapshot && withCurrentNames(snapshot, view.members),
    [snapshot, view.members],
  )
  type Change = {
    action: RoleAction
    message: string
    before: RoleSnapshot
  }
  const { send, saving: busy, lost, settle } = useWrite<Change>(connected)
  const { waiting, checked, recheck } = useWaiting(connected)
  const [needs, setNeeds] = useState({ reload: false, reading: false })
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState('')
  const [failed, setFailed] = useState<string | null>(null)
  const [conflict, setConflict] = useState(false)
  const [notice, setNotice] = useState('')
  const [mode, setMode] = useState<Mode | null>(null)
  const [tab, setTab] = useState<Tab>(view.canManageRoles ? 'Members' : 'Channels')
  const [dirty, setDirty] = useState(false)
  const [pending, setPending] = useState<() => void>()
  const [revision, setRevision] = useState(0)
  const permitted = view.canManageRoles || view.canManageChannels
  // Reading in the background doesn't disable the editor. Its conflict checks
  // run against the new snapshot, and a failure pauses it until a refresh.
  const load = useCallback(
    async (background = false) => {
      if (!permitted || !connected) return
      const revision = ++generation.current
      if (!background) setLoading(true)
      try {
        const next = await roleSnapshot(server)
        if (generation.current === revision) {
          setSnapshot(next)
          setError('')
          checked()
          return next
        }
      } catch (e) {
        if (generation.current === revision) setError(errorText(e))
      } finally {
        if (generation.current === revision) setLoading(false)
      }
    },
    [server, permitted, connected, checked],
  )
  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect
    void load()
    const requests = generation
    return () => {
      requests.current++
    }
  }, [load])
  useAdminChanges(server, () => void load(true), {
    kinds: ['channelsChanged'],
    members: view.members,
  })
  const avatars = useMemo(
    () => new Map(view.members.map((m) => [m.id, m.avatarId])),
    [view.members],
  )
  const channels = view.channels.filter((c) => c.kind >= 1 && c.kind <= 3)
  const member = data?.members.find((m) => m.id === mode?.id)
  const channel = channels.find((c) => c.id === mode?.id)
  const role = data?.roles.find((r) => r.id === mode?.id)
  const namedMod = data?.roles.find((r) => r.name.trim().toLowerCase() === 'mod')
  const canCreateMod = data?.administrator && !namedMod && data.createPosition !== null
  const paused = !connected || waiting
  const blocked = busy || paused || loading || !!error || !!lost
  const locked = tab === 'Channels' ? !data?.manageChannels : !data?.manageRoles
  const panel = useRef<HTMLDivElement>(null)
  const opener = useRef<HTMLElement | null>(null)
  useLayoutEffect(() => {
    if (mode) {
      if (!panel.current?.contains(document.activeElement))
        panel.current?.focus({ preventScroll: true })
    } else if (opener.current) {
      if (opener.current.isConnected) opener.current.focus({ preventScroll: true })
      else
        panel.current?.parentElement?.querySelector<HTMLInputElement>('input[type=search]')?.focus()
      opener.current = null
    }
  }, [mode, revision])

  function updateDirty(value: boolean) {
    setDirty(value)
    setNotice('')
    setFailed(null)
  }
  function change(next: Mode | null) {
    setMode(next)
    updateDirty(false)
    setConflict(false)
    setRevision((n) => n + 1)
  }
  function guard(action: () => void) {
    if (busy) return
    if (dirty) setPending(() => action)
    else action()
  }
  function select(next: Mode, button: HTMLElement) {
    if (mode?.kind === next.kind && mode.id === next.id) return
    guard(() => {
      opener.current = button
      change(next)
    })
  }
  function finish({ action, message }: Change, next?: RoleSnapshot) {
    if (mode?.kind === 'mod') {
      const created = next?.roles.find((r) => r.name === 'Mod')
      change(created ? { kind: 'edit', id: created.id } : null)
    } else change(action.kind === 'create' || action.kind === 'delete' ? null : mode)
    setNotice(message)
  }
  const mutate = async (action: RoleAction, message = 'Permissions saved.') => {
    if (!permitted || blocked || !snapshot) return
    const write = { action, message, before: snapshot }
    setFailed(null)
    setNotice('')
    try {
      const reply = await send(write, async () => {
        await roleAction(server, action)
        const [next] = await Promise.all([load(), refreshVoice(server)])
        return next
      })
      if (reply) finish(write, reply.answer)
      else {
        recheck()
        void load(true)
      }
    } catch (e) {
      if (e && typeof e === 'object' && 'code' in e && e.code === 'stale_role') {
        setConflict(true)
        await load()
      } else setFailed(errorText(e))
    }
  }
  // The answer to a change was lost. Only what the server has now says
  // whether it was made; sending it again is for the person to decide.
  const compare = useEffectEvent((write: Change, next: RoleSnapshot, rows?: Override[]) => {
    const outcome = roleOutcome(write.action, write.before, next, rows)
    settle()
    if (outcome === 'saved') finish(write, next)
    else if (outcome === 'changed' && dirty) setConflict(true)
    else setFailed('')
  })
  const unchecked = useEffectEvent((e: unknown) => setError(errorText(e)))
  useEffect(() => {
    if (!lost || waiting || !connected || !snapshot) return
    let active = true
    const overrides =
      lost.action.kind === 'override'
        ? roleOverrides(server, lost.action.channel)
        : Promise.resolve(undefined)
    overrides.then(
      (rows) => {
        if (active) compare(lost, snapshot, rows)
      },
      (e) => {
        if (active) unchecked(e)
      },
    )
    return () => {
      active = false
    }
  }, [lost, waiting, connected, snapshot, server])
  if (!permitted || !snapshot || !data)
    return (
      <AdminSurface
        title="Roles and permissions"
        className="admin-dialog role-dialog"
        close={close}
      >
        {!permitted ? (
          <p role="alert">Connect to the server with Manage roles or Manage channels permission.</p>
        ) : !connected ? null : error ? (
          <RefreshError error={error} busy={loading} retry={() => void load()} />
        ) : (
          <p role="status">Loading permissions…</p>
        )}
      </AdminSurface>
    )
  const held = dirty && needs.reload
  const unanswered = lost ? interruption(connected) : ''
  const editor: Editor = {
    data,
    snapshot,
    busy: blocked,
    paused,
    online: connected,
    held,
    lost: unanswered,
    report: setNeeds,
    dirty,
    conflict,
    failed,
    notice,
    save: mutate,
    updateDirty,
    close: () => change(null),
    reset: () => change(mode),
    reload: () =>
      guard(() => {
        change(mode)
        void load()
      }),
  }
  const unavailable =
    mode &&
    ((mode.kind === 'member' && !member) ||
      (mode.kind === 'channel' && !channel) ||
      (tab === 'Roles' && mode.id && !role))
  const fallback = !mode || mode.kind === 'delete' || mode.kind === 'mod' || unavailable
  const back = () => guard(() => change(null))
  return (
    <AdminSurface
      title="Roles and permissions"
      className="admin-dialog role-dialog"
      close={() => guard(close)}
      busy={busy}
      dirty={dirty}
      waiting={paused || needs.reading || !!lost}
      told={needs.reload || failed !== null || !!lost || !!error}
    >
      {error && connected && (
        <RefreshError error={error} busy={busy || loading} retry={() => void load()} />
      )}
      <div className="role-browser" data-selected={!!mode} data-paused={paused || held}>
        <nav aria-label="Permission settings">
          {(['Members', 'Roles', 'Channels'] as const).map((t) => (
            <button
              className="button secondary"
              key={t}
              aria-pressed={tab === t}
              disabled={busy || paused || held}
              onClick={() => {
                if (t !== tab)
                  guard(() => {
                    setTab(t)
                    change(null)
                  })
              }}
            >
              {t}
            </button>
          ))}
        </nav>
        {mode && (
          <button
            className="button secondary role-back"
            disabled={busy || paused || held}
            onClick={back}
          >
            <ChevronLeft size={16} aria-hidden />
            {tab}
          </button>
        )}
        {locked ? (
          <p role="note">
            {tab === 'Channels' ? 'Manage channels' : 'Manage roles'} permission is required.
          </p>
        ) : (
          <>
            <RoleList
              key={tab}
              tab={tab}
              mode={mode}
              server={server}
              channels={channels}
              editor={editor}
              avatars={avatars}
              namedMod={namedMod}
              canCreateMod={!!canCreateMod}
              select={select}
            />
            <div className="role-panel" key={revision} ref={panel} tabIndex={-1}>
              {mode && fallback && (unanswered || failed !== null) && (
                <p role="alert">{unanswered || failed || 'Couldn’t save.'}</p>
              )}
              {!mode ? (
                <div className="role-intro">
                  <h3>{introduction[tab][0]}</h3>
                  <p>{introduction[tab][1]}</p>
                </div>
              ) : unavailable ? (
                <>
                  <p role="alert">This selection is no longer available.</p>
                  <button className="button secondary" disabled={paused} onClick={back}>
                    Back
                  </button>
                </>
              ) : mode.kind === 'member' && member ? (
                <MemberRoles
                  member={member}
                  server={server}
                  avatar={avatars.get(member.id)}
                  own={view.ownUserId}
                  channels={channels}
                  editor={editor}
                />
              ) : mode.kind === 'edit' ? (
                <RoleEditor
                  role={role}
                  own={view.ownUserId}
                  editor={editor}
                  remove={() => {
                    if (role) change({ kind: 'delete', id: role.id, name: role.name })
                  }}
                />
              ) : mode.kind === 'delete' && role ? (
                <DeleteRole role={role} name={mode.name} editor={editor} />
              ) : mode.kind === 'mod' ? (
                <ModReview
                  disabled={blocked || !canCreateMod}
                  busy={busy || paused || !!lost}
                  cancel={editor.close}
                  apply={() =>
                    void mutate(
                      {
                        kind: 'create',
                        fields: { name: 'Mod', color: null, permissions: modMask },
                      },
                      'Mod created. No members assigned.',
                    )
                  }
                />
              ) : (
                mode.kind === 'channel' &&
                channel && (
                  <ChannelOverrides
                    server={server}
                    channel={channel}
                    editor={editor}
                    roleId={mode.role}
                    select={(id) => guard(() => change({ ...mode, role: id }))}
                    avatars={avatars}
                  />
                )
              )}
            </div>
          </>
        )}
      </div>
      {pending && (
        <Discard
          target={
            member
              ? memberName(member.name) + '’s roles'
              : (role?.name ?? (channel ? channelName(channel) : 'this role'))
          }
          cancel={() => setPending(undefined)}
          discard={() => {
            setPending(undefined)
            pending()
          }}
        />
      )}
    </AdminSurface>
  )
}

function DeleteRole({ name, role, editor }: { name: string; role: AdminRole; editor: Editor }) {
  const [confirmation, setConfirmation] = useState('')
  const disabled =
    editor.busy || role.isDefault || !role.editable || name !== role.name || confirmation !== name
  return (
    <form
      className="role-detail"
      onSubmit={(e) => {
        e.preventDefault()
        if (!disabled) void editor.save({ kind: 'delete', role: role.id })
      }}
    >
      <div className="role-scroll">
        <h3>Delete {name}?</h3>
        <p>This removes all member assignments and channel exceptions for this role.</p>
        <label>
          Type the role name to confirm
          <input
            autoFocus
            value={confirmation}
            readOnly={editor.paused}
            disabled={editor.busy && !editor.paused}
            onChange={(e) => {
              setConfirmation(e.target.value)
              editor.updateDirty(!!e.target.value)
            }}
          />
        </label>
      </div>
      <div className="role-footer">
        <button
          className="button secondary"
          type="button"
          disabled={editor.busy}
          onClick={editor.close}
        >
          Cancel
        </button>
        <button className="button primary danger" disabled={disabled}>
          Delete role permanently
        </button>
      </div>
    </form>
  )
}

function Discard({
  target,
  cancel,
  discard,
}: {
  target: string
  cancel: () => void
  discard: () => void
}) {
  return (
    <dialog
      className="admin-discard"
      aria-labelledby="discard-role"
      ref={useAdminDialog()}
      onCancel={(e) => {
        e.preventDefault()
        e.stopPropagation()
        cancel()
      }}
    >
      <h2 id="discard-role">Discard changes to {target}?</h2>
      <p>Your changes won’t take effect if you leave without saving.</p>
      <div>
        <button className="button secondary" autoFocus onClick={cancel}>
          Keep editing
        </button>
        <button className="button primary" onClick={discard}>
          Discard
        </button>
      </div>
    </dialog>
  )
}

function RefreshError({ error, busy, retry }: { error: string; busy: boolean; retry: () => void }) {
  return (
    <div role="alert">
      {error}{' '}
      <button type="button" className="button secondary" disabled={busy} onClick={retry}>
        Refresh
      </button>
    </div>
  )
}
