import { AdminSurface } from '../settings/AdminSurface'
import { useTime } from '../display/time'
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { ModerationPage } from '../../lib/generated/ModerationPage'
import { moderateMember, moderationPage } from './moderation'
import { errorText } from '../chat/api'
import { interrupted, interruption, useRetry, useWaiting, useWrite } from './useWrite'
import './admin.css'
import { Ellipsis } from 'lucide-react'
import { flushSync } from 'react-dom'
import { ActionMenu } from '../../components/ActionMenu'
import { DeleteAccount, MemberDevices, type Person } from './MemberAccess'
import '../profile/device-list.css'
type Props = {
  server: string
  serverName: string
  connected: boolean
  permitted: boolean
  openRoles: () => void
  close: () => void
}
type Target = { kind: 'kick' | 'ban' | 'unban'; id: string; username: string; banned?: boolean }
const done = {
  kick: (name: string) => `${name} was disconnected.`,
  ban: (name: string) => `${name} was banned.`,
  unban: (name: string) => `Ban lifted for ${name}.`,
}
const unconfirmed =
  'Your action was not confirmed. Refresh to check the current state before retrying.'
/** Whether the server shows that it was done, or null when it can't say. */
async function outcome(serverId: string, { kind, id, username, banned }: Target) {
  if (kind === 'kick' || banned) return null
  const bans = kind === 'unban'
  const page = await moderationPage({ serverId, bans, before: null, query: username })
  if (bans)
    return page.bans.some(({ userId }) => userId === id) ? false : page.nextCursor ? null : true
  return page.members.find((member) => member.id === id)?.banned ?? null
}
export function MemberManager(props: Props) {
  return <MemberPanel key={`${props.server}:${props.permitted}`} {...props} />
}
function MemberPanel({ server, serverName, connected, permitted, openRoles, close }: Props) {
  const { dateTime } = useTime()
  const date = (value: string | null) => {
    const ms = value === null ? NaN : Number(value)
    return Number.isFinite(new Date(ms).getTime()) ? dateTime.format(ms) : 'Unavailable'
  }
  const alive = useRef(false)
  const generation = useRef(0)
  const [page, setPage] = useState<ModerationPage | null>(null)
  const [bans, setBans] = useState(false)
  const [query, setQuery] = useState('')
  const [search, setSearch] = useState('')
  const [cursors, setCursors] = useState<(string | null)[]>([null])
  const [loading, setLoading] = useState(true)
  const { send, saving: busy, lost, settle } = useWrite<Target>(connected)
  const [error, setError] = useState('')
  const [uncertain, setUncertain] = useState('')
  const [notice, setNotice] = useState('')
  const [target, setTarget] = useState<Target | null>(null)
  const [reason, setReason] = useState('')
  const [devices, setDevices] = useState<Person>()
  const [deleting, setDeleting] = useState<Person>()
  const [duration, setDuration] = useState('86400')
  const [confirmation, setConfirmation] = useState('')
  const [revision, setRevision] = useState(0)
  const again = useCallback(() => setRevision((v) => v + 1), [])
  const { waiting, failures, checked, failed, recheck } = useWaiting(connected)
  useRetry(failures, again)
  const allowed = connected && permitted
  const paused = !connected || waiting || !!lost
  const before = cursors[cursors.length - 1]
  useEffect(() => {
    alive.current = true
    return () => {
      alive.current = false
    }
  }, [])
  useEffect(() => {
    const current = ++generation.current
    if (!allowed) return
    void moderationPage({
      serverId: server,
      bans,
      before,
      query: search,
    })
      .then((next) => {
        if (!alive.current || generation.current !== current) return
        setPage(next)
        setError('')
        checked()
      })
      .catch((e) => {
        if (!alive.current || generation.current !== current) return
        setError(errorText(e))
        failed()
      })
      .finally(() => {
        if (alive.current && generation.current === current) setLoading(false)
      })
  }, [server, allowed, bans, before, search, revision, checked, failed])
  // The answer to an action was lost. Ask the server; never send it again.
  useEffect(() => {
    if (!lost || !allowed || waiting) return
    let active = true
    outcome(server, lost).then(
      (made) => {
        if (!active) return
        settle()
        if (made) {
          setTarget(null)
          setNotice(done[lost.kind](lost.username))
        } else setUncertain(made === false ? interrupted.refused : unconfirmed)
      },
      () => {
        if (!active) return
        settle()
        setUncertain(unconfirmed)
      },
    )
    return () => {
      active = false
    }
  }, [lost, allowed, waiting, server, settle])
  const reload = () => {
    setLoading(true)
    setError('')
    setUncertain('')
    setPage(null)
    again()
  }
  const select = (next: Target) => {
    setTarget(next)
    setReason('')
    setDuration('86400')
    setConfirmation('')
    setError('')
    setUncertain('')
    setNotice('')
  }
  const submit = async () => {
    if (
      !target ||
      busy ||
      loading ||
      paused ||
      !allowed ||
      [...reason].length > 500 ||
      confirmation !== target.username
    )
      return
    setError('')
    setUncertain('')
    setNotice('')
    try {
      const reply = await send(target, () =>
        moderateMember(server, {
          kind: target.kind,
          userId: target.id,
          reason,
          durationSeconds: target.kind === 'ban' && duration !== '' ? Number(duration) : null,
        }),
      )
      if (!alive.current) return
      if (!reply) {
        recheck()
        again()
        return
      }
      setNotice(done[target.kind](target.username))
      setTarget(null)
      reload()
    } catch (e) {
      if (alive.current) setError(errorText(e))
    }
  }
  const person = (m: ModerationPage['members'][number]): Person => ({
    id: m.id,
    name: m.name,
    username: m.username,
    banned: m.banned,
    administrator: m.administrator,
  })
  // Back in the list, focus the menu that was used, or the news of what happened.
  const said = useRef<HTMLParagraphElement>(null)
  const opened = useRef<string>(undefined)
  useLayoutEffect(() => {
    if (devices || deleting || !opened.current) return
    document.getElementById(opened.current)?.focus({ preventScroll: true })
    opened.current = undefined
  }, [devices, deleting])
  const open = (member: Person, show: (member: Person) => void) => {
    opened.current = `member-actions-${member.id}`
    setNotice('')
    show(member)
  }
  const blocked = loading || busy || paused || !permitted
  return (
    <AdminSurface
      title="Members & moderation"
      className="admin-dialog member-manager"
      close={close}
      busy={busy}
      dirty={!!target && !!(reason || confirmation)}
      waiting={paused}
      told={!!error || !!uncertain || !!notice}
    >
      {!permitted ? (
        <p role="alert">Connect with moderator permissions to manage members.</p>
      ) : devices ? (
        <MemberDevices
          person={devices}
          server={server}
          serverName={serverName}
          connected={connected}
          back={() => setDevices(undefined)}
          deleteAccount={() => {
            setDeleting(devices)
            setDevices(undefined)
          }}
        />
      ) : (
        <>
          <p>
            Actions are checked by the server. You cannot moderate yourself or members protected by
            the role hierarchy. Manage role assignments in Roles and permissions.
          </p>
          <div className="channel-tools">
            <button
              className="button secondary"
              aria-pressed={!bans}
              disabled={blocked || !!target}
              onClick={() => {
                setBans(false)
                setCursors([null])
                reload()
              }}
            >
              Members
            </button>
            <button
              className="button secondary"
              aria-pressed={bans}
              disabled={blocked || !!target || !page?.canBan}
              onClick={() => {
                setBans(true)
                setCursors([null])
                reload()
              }}
            >
              Active bans
            </button>
            <button
              className="button secondary"
              disabled={!allowed || loading || busy || !!target}
              onClick={reload}
            >
              Refresh
            </button>
          </div>
          <form
            className="channel-tools"
            onSubmit={(e) => {
              e.preventDefault()
              if (!blocked && !target) {
                setSearch(query.trim())
                setCursors([null])
                reload()
              }
            }}
          >
            <label>
              Search members
              <input
                value={query}
                maxLength={100}
                readOnly={paused}
                disabled={!paused && (blocked || !!target)}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Username or display name"
              />
            </label>
            <button className="button secondary" disabled={blocked || !!target}>
              Search
            </button>
          </form>
          {lost ? (
            <p role="alert">{interruption(connected)}</p>
          ) : uncertain ? (
            <p role="alert">{uncertain}</p>
          ) : (
            error &&
            connected && (
              <p role="alert">
                {error} {unconfirmed}
              </p>
            )
          )}
          {notice && (
            <p role="status" ref={said} tabIndex={-1}>
              {notice}
            </p>
          )}
          {connected && loading && <p role="status">Loading…</p>}
          {(!loading || !connected) && page && (
            <>
              <p>
                {bans
                  ? 'Only currently active bans are listed. Refresh to check expiration and changes from other moderators.'
                  : 'Last session activity records authentication/session activity, not an exact last-online time.'}
              </p>
              <div className="invite-table-wrap">
                <table>
                  <thead>
                    <tr>
                      <th>Member</th>
                      <th>Roles</th>
                      {bans ? (
                        <>
                          <th>Ban details</th>
                          <th>Expires</th>
                        </>
                      ) : (
                        <>
                          <th>Joined</th>
                          <th>Last session activity</th>
                        </>
                      )}
                      <th>Actions</th>
                    </tr>
                  </thead>
                  <tbody>
                    {!bans &&
                      page.members.map((member) => (
                        <tr key={member.id}>
                          <td>
                            <strong>{member.name}</strong>
                            <br />@{member.username}
                            {member.disabled && <p>Disabled</p>}
                            {member.banned && <p>Banned</p>}
                          </td>
                          <td>
                            {member.roles.map((role, index) => (
                              <span className="member-role" key={index}>
                                {role}
                              </span>
                            ))}
                          </td>
                          <td>{date(member.joinedAt)}</td>
                          <td>{date(member.lastSessionAt)}</td>
                          <td>
                            {(member.canKick || member.canBan || member.canManageAccount) && (
                              <ActionMenu
                                triggerId={`member-actions-${member.id}`}
                                label={`Actions for ${member.name}`}
                                className="button secondary member-more"
                                disabled={blocked || !!target}
                                actions={[
                                  {
                                    label: 'Kick…',
                                    hidden: !member.canKick,
                                    onSelect: () =>
                                      select({
                                        kind: 'kick',
                                        id: member.id,
                                        username: member.username,
                                      }),
                                  },
                                  {
                                    label: 'Ban…',
                                    hidden: !member.canBan,
                                    onSelect: () =>
                                      select({
                                        kind: 'ban',
                                        id: member.id,
                                        username: member.username,
                                        banned: member.banned,
                                      }),
                                  },
                                  {
                                    label: 'Devices…',
                                    hidden: !member.canManageAccount,
                                    divider: member.canKick || member.canBan,
                                    onSelect: () => open(person(member), setDevices),
                                  },
                                  {
                                    label: 'Delete account…',
                                    hidden: !member.canManageAccount,
                                    onSelect: () => open(person(member), setDeleting),
                                  },
                                ]}
                              >
                                <Ellipsis size={18} aria-hidden />
                              </ActionMenu>
                            )}
                          </td>
                        </tr>
                      ))}
                    {bans &&
                      page.bans.map((ban) => (
                        <tr key={ban.id}>
                          <td>
                            <strong>{ban.name}</strong>
                            <br />@{ban.username}
                          </td>
                          <td>
                            {ban.roles.map((role, index) => (
                              <span className="member-role" key={index}>
                                {role}
                              </span>
                            ))}
                          </td>
                          <td>
                            <p>{ban.reason || 'No reason provided'}</p>
                            <small>
                              By @{ban.bannedBy} · {date(ban.createdAt)}
                            </small>
                          </td>
                          <td>{ban.expiresAt === null ? 'Permanent' : date(ban.expiresAt)}</td>
                          <td>
                            <button
                              className="button secondary"
                              disabled={blocked || !!target || !ban.canUnban}
                              onClick={() =>
                                select({ kind: 'unban', id: ban.userId, username: ban.username })
                              }
                            >
                              Unban
                            </button>
                          </td>
                        </tr>
                      ))}
                  </tbody>
                </table>
              </div>
              {(bans ? page.bans : page.members).length === 0 && (
                <p>No {bans ? 'active bans' : 'members'} match this search.</p>
              )}
              <div className="channel-tools">
                <button
                  className="button secondary"
                  disabled={blocked || !!target || cursors.length < 2}
                  onClick={() => {
                    setCursors((v) => v.slice(0, -1))
                    reload()
                  }}
                >
                  Previous page
                </button>
                <span>Page {cursors.length}</span>
                <button
                  className="button secondary"
                  disabled={blocked || !!target || !page.nextCursor}
                  onClick={() => {
                    setCursors((v) => [...v, page.nextCursor])
                    reload()
                  }}
                >
                  Next page
                </button>
              </div>
            </>
          )}
          {target && (
            <form
              className="invite-confirm"
              onSubmit={(e) => {
                e.preventDefault()
                void submit()
              }}
            >
              <h3>
                {target.kind === 'unban' ? 'Unban' : target.kind === 'ban' ? 'Ban' : 'Kick'} @
                {target.username}
              </h3>
              <p>
                {target.kind === 'kick'
                  ? 'Disconnect all current sessions. This member may reconnect immediately.'
                  : target.kind === 'ban'
                    ? 'Disconnect all sessions and prevent sign-in until the ban expires or is lifted.'
                    : 'Allow this member to sign in again. All active bans for this member will be lifted.'}
              </p>
              {target.kind !== 'unban' && (
                <label>
                  Reason (optional)
                  <textarea
                    value={reason}
                    readOnly={paused}
                    disabled={busy}
                    maxLength={1000}
                    onChange={(e) => setReason(e.target.value)}
                  />
                  <small>{[...reason].length}/500 characters</small>
                </label>
              )}
              {target.kind === 'ban' && (
                <label>
                  Ban duration
                  <select
                    value={duration}
                    disabled={busy || paused}
                    onChange={(e) => setDuration(e.target.value)}
                  >
                    <option value="3600">1 hour</option>
                    <option value="86400">1 day</option>
                    <option value="604800">7 days</option>
                    <option value="2592000">30 days</option>
                    <option value="">Permanent</option>
                  </select>
                </label>
              )}
              <label>
                Type {target.username} to confirm
                <input
                  autoFocus
                  value={confirmation}
                  readOnly={paused}
                  disabled={busy}
                  onChange={(e) => setConfirmation(e.target.value)}
                  autoComplete="off"
                />
              </label>
              <div className="channel-tools">
                <button
                  type="button"
                  className="button secondary"
                  disabled={busy || !connected}
                  onClick={() => {
                    setTarget(null)
                    setUncertain('')
                    setError('')
                  }}
                >
                  Cancel action
                </button>
                <button
                  className="button primary danger"
                  disabled={blocked || confirmation !== target.username || [...reason].length > 500}
                >
                  {busy ? 'Submitting…' : 'Confirm action'}
                </button>
              </div>
            </form>
          )}
        </>
      )}
      {deleting && (
        <DeleteAccount
          person={deleting}
          server={server}
          connected={connected}
          keep={() => setDeleting(undefined)}
          openRoles={() => {
            setDeleting(undefined)
            openRoles()
          }}
          done={() => {
            opened.current = undefined
            flushSync(() => {
              setNotice(`${deleting.name}’s account was deleted.`)
              setDeleting(undefined)
              reload()
            })
            said.current?.focus({ preventScroll: true })
          }}
        />
      )}
    </AdminSurface>
  )
}
