import { ChevronDown, ChevronUp, Trash2 } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import type { ServerView } from '../../lib/generated/ServerView'
import type { RoleSnapshot } from '../../lib/generated/RoleSnapshot'
import type { RoleAction } from '../../lib/generated/RoleAction'
import type { AdminRole } from '../../lib/generated/AdminRole'
import type { RoleMember } from '../../lib/generated/RoleMember'
import { errorText, onChatEvent } from '../chat/api'
import { refreshVoice } from '../voice/store'
import { roleSnapshot, roleAction, modMask, roleDescription } from './roles'
import { RoleEditor } from './RoleEditor'
import { MemberRoles } from './MemberRoles'
import { ChannelOverrides } from './ChannelOverrides'
import { AdminSurface } from '../settings/AdminSurface'
import { ModReview } from './RoleAccess'
import './admin.css'
import './role-levels.css'
type Props = { server: string; view: ServerView; connected: boolean; close: () => void }
type Mode =
  | { kind: 'edit'; role: AdminRole | null }
  | { kind: 'assign'; member: RoleMember; baseline: AdminRole[]; saved?: boolean; dirty?: boolean }
  | { kind: 'mod'; create: boolean }
  | { kind: 'delete'; role: AdminRole }
export function RoleManager(props: Props) {
  return (
    <RolePanel
      key={`${props.server}:${props.view.ownUserId}:${props.connected}:${props.view.canManageRoles}:${props.view.canManageChannels}`}
      {...props}
    />
  )
}
function RolePanel({ server, view, connected, close }: Props) {
  const alive = useRef(false)
  const generation = useRef(0)
  const [data, setData] = useState<RoleSnapshot | null>(null)
  const [busy, setBusy] = useState(false)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const [mode, setMode] = useState<Mode | null>(null)
  const [tab, setTab] = useState('roles')
  const [query, setQuery] = useState('')
  const [dragged, setDragged] = useState('')
  const [confirmation, setConfirmation] = useState('')
  const [saved, setSaved] = useState(0)
  const permitted = connected && (view.canManageRoles || view.canManageChannels)
  const load = useCallback(async () => {
    if (!permitted) return
    const revision = ++generation.current
    setLoading(true)
    try {
      const next = await roleSnapshot(server)
      if (alive.current && generation.current === revision) setData(next)
    } catch (e) {
      if (alive.current && generation.current === revision) {
        setData(null)
        setError(errorText(e))
      }
    } finally {
      if (alive.current && generation.current === revision) setLoading(false)
    }
  }, [server, permitted])
  useEffect(() => {
    alive.current = true
    return () => {
      alive.current = false
    }
  }, [])
  useEffect(() => {
    // Synchronize this dialog with the server's live role and member state.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    void load()
    const requests = generation
    const stop = onChatEvent((e) => {
      if (
        e.serverId === server &&
        ['membersChanged', 'channelsChanged', 'resynced'].includes(e.event.kind)
      )
        void load()
    })
    return () => {
      requests.current++
      stop()
    }
  }, [load, server])
  const mutate = async (action: RoleAction) => {
    if (!permitted || busy || loading) return
    setBusy(true)
    setError('')
    setNotice('')
    try {
      await roleAction(server, action)
      if (!alive.current) return
      if (action.kind === 'assign' && mode?.kind === 'assign') {
        setMode({
          ...mode,
          member: { ...mode.member, roleIds: action.roles },
          saved: true,
          dirty: false,
        })
      } else setMode(null)
      setConfirmation('')
      setSaved((n) => n + 1)
      setNotice(
        mode?.kind === 'mod'
          ? 'Mod created. No members assigned.'
          : action.kind === 'assign'
            ? ''
            : 'Permissions saved.',
      )
      await refreshVoice(server)
      if (alive.current) await load()
    } catch (e) {
      if (alive.current) setError(errorText(e))
    } finally {
      if (alive.current) setBusy(false)
    }
  }
  const namedMod = data?.roles.find((role) => role.name.trim().toLowerCase() === 'mod')
  const canCreateMod = data?.administrator && !namedMod && data.createPosition !== null
  const counts = new Map<string, number>()
  for (const member of data?.members ?? [])
    for (const id of member.roleIds) counts.set(id, (counts.get(id) ?? 0) + 1)
  function showTab(next: string) {
    setTab(next)
    setNotice('')
    setMode(null)
  }
  const review = mode?.kind === 'mod' || mode?.kind === 'assign'
  return (
    <AdminSurface
      title="Roles and permissions"
      className="admin-dialog role-dialog"
      close={close}
      busy={busy}
      dirty={
        mode?.kind === 'assign'
          ? mode.dirty
          : mode?.kind === 'edit' || (mode?.kind === 'delete' && confirmation !== '')
      }
    >
      {!permitted && (
        <p role="alert">Connect to the server with Manage roles or Manage channels permission.</p>
      )}
      {error && <p role="alert">{error}</p>}
      {notice && (mode || tab !== 'roles') && <p role="status">{notice}</p>}
      {!review && (
        <nav className="channel-tools" aria-label="Permission settings">
          {['roles', 'members', 'overrides'].map((t) => (
            <button
              key={t}
              className="button secondary"
              disabled={busy || !!mode}
              aria-pressed={tab === t}
              onClick={() => showTab(t)}
            >
              {t === 'roles' ? 'Roles' : t === 'members' ? 'Member roles' : 'Channel overrides'}
            </button>
          ))}
          <button
            className="button secondary"
            disabled={busy || !permitted || loading || !!mode}
            onClick={() => void load()}
          >
            Refresh
          </button>
        </nav>
      )}
      {loading && <p role="status">Refreshing permissions…</p>}
      {permitted && data && (
        <>
          {mode?.kind === 'mod' && (
            <ModReview
              create={mode.create}
              disabled={
                busy || loading || (mode.create ? !canCreateMod : namedMod?.permissions !== modMask)
              }
              cancel={() => setMode(null)}
              apply={() =>
                mode.create
                  ? void mutate({
                      kind: 'create',
                      fields: { name: 'Mod', color: null, permissions: modMask },
                    })
                  : showTab('members')
              }
            />
          )}
          {mode?.kind === 'edit' && (
            <RoleEditor
              key={mode.role?.id ?? 'new'}
              own={view.ownUserId}
              original={mode.role}
              data={data}
              busy={busy || loading}
              save={mutate}
              cancel={() => setMode(null)}
            />
          )}
          {mode?.kind === 'assign' && (
            <MemberRoles
              key={mode.member.id + saved}
              saved={!!mode.saved}
              updateDirty={(dirty) => setMode({ ...mode, dirty })}
              server={server}
              baseline={mode.baseline}
              channels={view.channels}
              all={() => showTab('roles')}
              original={mode.member}
              data={data}
              own={view.ownUserId}
              busy={busy || loading}
              save={mutate}
              cancel={() => setMode(null)}
            />
          )}
          {mode?.kind === 'delete' && (
            <form
              className="role-delete"
              onSubmit={(e) => {
                e.preventDefault()
                if (confirmation === mode.role.name)
                  void mutate({ kind: 'delete', role: mode.role.id })
              }}
            >
              <h3>Delete {mode.role.name}?</h3>
              <p>This removes all member assignments and channel overrides for this role.</p>
              <label>
                Type the role name to confirm
                <input
                  autoFocus
                  value={confirmation}
                  disabled={busy}
                  onChange={(e) => setConfirmation(e.target.value)}
                />
              </label>
              <div className="role-editor-actions">
                <button
                  className="button primary danger"
                  disabled={
                    busy ||
                    loading ||
                    confirmation !== mode.role.name ||
                    !data.manageRoles ||
                    !data.roles.find((r) => r.id === mode.role.id)?.editable
                  }
                >
                  Delete role permanently
                </button>
                <button
                  type="button"
                  className="button secondary"
                  disabled={busy}
                  onClick={() => {
                    setMode(null)
                    setConfirmation('')
                  }}
                >
                  Cancel
                </button>
              </div>
            </form>
          )}
          {!mode && tab === 'roles' && (
            <>
              <div className="role-options">
                <button
                  className="button secondary"
                  disabled={busy || loading || !data.manageRoles || data.createPosition === null}
                  onClick={() => setMode({ kind: 'edit', role: null })}
                >
                  Create role
                </button>
                {canCreateMod && (
                  <button
                    className="button primary"
                    disabled={busy || loading}
                    onClick={() => setMode({ kind: 'mod', create: true })}
                  >
                    Create Mod
                  </button>
                )}
                {notice ? (
                  <small role="status">{notice}</small>
                ) : (
                  !canCreateMod && (
                    <small>
                      {namedMod && namedMod.permissions !== modMask
                        ? 'A role named Mod already exists. Review it before editing.'
                        : 'Highest role first'}
                    </small>
                  )
                )}
              </div>
              <ol className="role-list">
                {data.roles.map((r, index) => {
                  const count = counts.get(r.id) ?? 0
                  const mod = namedMod?.id === r.id && r.permissions === modMask
                  const canEdit = !busy && !loading && data.manageRoles && r.editable
                  return (
                    <li
                      key={r.id}
                      draggable={
                        !busy && !loading && data.manageRoles && data.supportsV2 && r.editable
                      }
                      onDragStart={(e) => {
                        setDragged(r.id)
                        e.dataTransfer.setData('text/plain', r.id)
                      }}
                      onDragEnd={() => setDragged('')}
                      onDragOver={(e) => {
                        if (r.editable && dragged !== r.id) e.preventDefault()
                      }}
                      onDrop={(e) => {
                        e.preventDefault()
                        if (
                          data.manageRoles &&
                          data.supportsV2 &&
                          r.editable &&
                          data.roles.find((v) => v.id === dragged)?.editable &&
                          dragged !== r.id
                        )
                          void mutate({ kind: 'move', role: dragged, before: r.id })
                        setDragged('')
                      }}
                    >
                      <div className="role-info">
                        <div>
                          <strong>
                            {r.color !== null && (
                              <span
                                className="role-swatch"
                                style={{
                                  backgroundColor: '#' + r.color.toString(16).padStart(6, '0'),
                                }}
                              />
                            )}
                            {r.name}
                          </strong>
                          <small>
                            {r.isDefault
                              ? 'Automatic'
                              : !r.editable
                                ? 'Protected'
                                : count === 0
                                  ? 'Unassigned'
                                  : count === 1
                                    ? '1 member'
                                    : count + ' members'}
                          </small>
                        </div>
                        <small>
                          {mod
                            ? 'Moderates chat and voice. Can kick members.'
                            : roleDescription(r.permissions)}
                        </small>
                      </div>
                      <div className="role-actions">
                        {mod && (
                          <button
                            className="button secondary"
                            aria-label="Review Mod"
                            disabled={busy || loading}
                            onClick={() => setMode({ kind: 'mod', create: false })}
                          >
                            Review
                          </button>
                        )}
                        <button
                          className={'button secondary' + (mod ? ' role-extra' : '')}
                          aria-label={'Edit ' + r.name}
                          disabled={!canEdit}
                          onClick={() => setMode({ kind: 'edit', role: r })}
                        >
                          Edit
                        </button>
                        <button
                          className="button secondary role-extra"
                          aria-label={`Move ${r.name} up`}
                          disabled={
                            busy ||
                            loading ||
                            !data.manageRoles ||
                            !data.supportsV2 ||
                            !r.editable ||
                            !data.roles[index - 1]?.editable
                          }
                          onClick={() =>
                            void mutate({
                              kind: 'move',
                              role: r.id,
                              before: data.roles[index - 1]!.id,
                            })
                          }
                        >
                          <ChevronUp aria-hidden size={18} />
                        </button>
                        <button
                          className="button secondary role-extra"
                          aria-label={`Move ${r.name} down`}
                          disabled={
                            busy ||
                            loading ||
                            !data.manageRoles ||
                            !data.supportsV2 ||
                            !r.editable ||
                            !data.roles[index + 1]?.editable ||
                            (index + 2 < data.roles.length && !data.roles[index + 2]?.editable)
                          }
                          onClick={() =>
                            void mutate({
                              kind: 'move',
                              role: r.id,
                              before: data.roles[index + 2]?.id ?? null,
                            })
                          }
                        >
                          <ChevronDown aria-hidden size={18} />
                        </button>
                        <button
                          className="button secondary role-extra"
                          aria-label={'Delete ' + r.name}
                          title={'Delete ' + r.name}
                          disabled={!canEdit || r.isDefault}
                          onClick={() => setMode({ kind: 'delete', role: r })}
                        >
                          <Trash2 aria-hidden size={16} />
                        </button>
                      </div>
                    </li>
                  )
                })}
              </ol>
            </>
          )}
          {!mode && tab === 'members' && (
            <>
              <label>
                Find a member
                <input value={query} onChange={(e) => setQuery(e.target.value)} />
              </label>
              <ul className="role-list">
                {data.members
                  .filter((m) => m.name.toLowerCase().includes(query.toLowerCase()))
                  .map((m) => (
                    <li key={m.id}>
                      <strong>{m.name}</strong>
                      <small>
                        {data.roles
                          .filter((r) => r.isDefault || m.roleIds.includes(r.id))
                          .map((r) => r.name)
                          .join(', ')}
                      </small>
                      <button
                        className="button secondary"
                        disabled={busy || loading || !m.editable}
                        onClick={() => setMode({ kind: 'assign', member: m, baseline: data.roles })}
                      >
                        Assign roles to {m.name}
                      </button>
                    </li>
                  ))}
              </ul>
            </>
          )}
          {!mode &&
            tab === 'overrides' &&
            (data.manageChannels ? (
              <ChannelOverrides
                key={saved}
                server={server}
                channels={view.channels}
                data={data}
                busy={busy || loading}
                save={mutate}
              />
            ) : (
              <p>Manage channels permission is required to read and edit overrides.</p>
            ))}
        </>
      )}
    </AdminSurface>
  )
}
