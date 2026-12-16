import { X } from 'lucide-react'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { errorText } from '../../lib/errors'
import type { ChannelFields } from '../../lib/generated/ChannelFields'
import type { RoomSettingsSnapshot } from '../../lib/generated/RoomSettingsSnapshot'
import type { MemberView } from '../../lib/generated/MemberView'
import {
  channelAction,
  validFields,
  roomSettingsSnapshot,
  roomAdmins,
  roomAccess,
} from '../admin/channels'
import {
  overrideValue,
  permissions,
  roleAction,
  roleOverrides,
  setOverride,
  type Override,
} from '../admin/roles'
import './room-settings.css'

type Tab = 'Settings' | 'Access' | 'Room admins' | 'Delete'
type Location = { server: string; channel: string }
type Run = (work: () => Promise<void>, dismiss?: boolean) => Promise<void>

export function RoomSettings({
  server,
  channel,
  name,
  label,
  manager,
  inviteOnly,
  members,
  unavailable,
  close,
}: Location & {
  name: string
  label: string
  manager: boolean
  inviteOnly?: boolean
  members: MemberView[]
  unavailable: string
  close: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const pending = useRef(false)
  const [tab, setTab] = useState<Tab>('Settings')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [confirmation, setConfirmation] = useState('')
  useLayoutEffect(() => {
    const modal = dialog.current!
    modal.showModal()
    return () => modal.close()
  }, [])
  const run: Run = async (work, dismiss = true) => {
    if (pending.current || unavailable) return
    pending.current = true
    setBusy(true)
    setError('')
    try {
      await work()
      if (dismiss && dialog.current?.open) close()
    } catch (cause) {
      if (dialog.current?.open) setError(errorText(cause))
    } finally {
      pending.current = false
      if (dialog.current?.open) setBusy(false)
    }
  }
  const active = tab === 'Room admins' && !manager ? 'Settings' : tab
  const navigate = (next: Tab) => {
    setError('')
    setConfirmation('')
    setTab(next)
  }
  return (
    <dialog
      ref={dialog}
      className="room-settings"
      data-section={unavailable ? 'Unavailable' : active}
      aria-labelledby="room-settings-title"
      aria-describedby="room-settings-location"
      onCancel={(event) => {
        event.preventDefault()
        if (!pending.current) {
          if (active === 'Delete' && !unavailable) navigate('Settings')
          else close()
        }
      }}
    >
      <header>
        <div>
          <h2 id="room-settings-title">Room settings</h2>
          <p id="room-settings-location">
            {name} · {label}
          </p>
        </div>
        <button
          className="room-close"
          aria-label="Close room settings"
          disabled={busy}
          onClick={close}
        >
          <X size={18} />
        </button>
      </header>
      {unavailable ? (
        <p className="room-message" role="status">
          {unavailable}
        </p>
      ) : (
        <>
          {active !== 'Delete' && (
            <nav aria-label="Room settings sections">
              {(['Settings', 'Access', ...(manager ? ['Room admins' as const] : [])] as const).map(
                (item) => (
                  <button
                    key={item}
                    className="button secondary"
                    aria-pressed={active === item}
                    disabled={busy}
                    onClick={() => navigate(item)}
                  >
                    {item}
                  </button>
                ),
              )}
            </nav>
          )}
          {error && (
            <p className="room-message" role="alert">
              {error}
            </p>
          )}
          {active === 'Delete' ? (
            <form
              onSubmit={(event) => {
                event.preventDefault()
                if (confirmation === name)
                  void run(() => channelAction(server, { kind: 'delete', channel }))
              }}
            >
              <div className="room-fields">
                <h3>Delete {name}?</h3>
                <label>
                  Type the room name to confirm deletion.
                  <input
                    autoFocus
                    disabled={busy}
                    value={confirmation}
                    onChange={(e) => setConfirmation(e.target.value)}
                  />
                </label>
              </div>
              <footer>
                <button
                  type="button"
                  className="button secondary"
                  disabled={busy}
                  onClick={() => navigate('Settings')}
                >
                  Cancel
                </button>
                <button className="button primary" disabled={busy || confirmation !== name}>
                  Delete room
                </button>
              </footer>
            </form>
          ) : active === 'Room admins' ? (
            <AdminList server={server} channel={channel} members={members} busy={busy} run={run} />
          ) : (
            <>
              {active === 'Access' && inviteOnly && (
                <AdminList
                  invitations
                  server={server}
                  channel={channel}
                  members={members}
                  busy={busy}
                  run={run}
                />
              )}
              <RoomEditor
                key={active}
                tab={active}
                server={server}
                channel={channel}
                busy={busy}
                run={run}
                remove={() => navigate('Delete')}
              />
            </>
          )}
        </>
      )}
    </dialog>
  )
}

function RoomEditor(
  props: Location & { tab: 'Settings' | 'Access'; busy: boolean; run: Run; remove: () => void },
) {
  const { server, channel, tab } = props
  const [data, setData] = useState<RoomSettingsSnapshot>()
  const [rules, setRules] = useState<Override[]>([])
  const [error, setError] = useState('')
  useEffect(() => {
    let current = true
    void Promise.all([
      roomSettingsSnapshot(server, channel),
      tab === 'Access' ? roleOverrides(server, channel) : Promise.resolve([]),
    ])
      .then(([room, rows]) => {
        if (current) {
          setData(room)
          setRules(rows)
        }
      })
      .catch((cause) => {
        if (current) setError(errorText(cause))
      })
    return () => {
      current = false
    }
  }, [server, channel, tab])
  if (!data)
    return (
      <p className="room-message" role={error ? 'alert' : 'status'}>
        {error || 'Loading room settings…'}
      </p>
    )
  return tab === 'Settings' ? (
    <SettingsForm {...props} data={data} />
  ) : (
    <AccessForm {...props} data={data} rules={rules} />
  )
}

function SettingsForm({
  server,
  channel,
  busy,
  run,
  data,
  remove,
}: Location & { busy: boolean; run: Run; data: RoomSettingsSnapshot; remove: () => void }) {
  const room = data.channel
  const [saved, setSaved] = useState<ChannelFields & { slowModeSeconds: number }>(room)
  const [slowMode, setSlowMode] = useState(room.slowModeSeconds)
  const [confirmed, setConfirmed] = useState(false)
  const [fields, setFields] = useState<ChannelFields>({
    name: room.name,
    topic: room.topic,
    profile: room.profile,
    userLimit: room.userLimit,
    bitrate: room.bitrate,
  })
  return (
    <form
      className={room.kind === 3 ? 'room-voice-fields' : 'room-text-fields'}
      onChange={() => setConfirmed(false)}
      onSubmit={(e) => {
        e.preventDefault()
        void run(async () => {
          const checked = validFields(fields, room.kind, data.profiles)
          const current = (await roomSettingsSnapshot(server, channel)).channel
          if (
            current.kind !== room.kind ||
            current.slowModeSeconds !== saved.slowModeSeconds ||
            (Object.keys(fields) as (keyof ChannelFields)[]).some(
              (key) => current[key] !== saved[key],
            )
          )
            throw new Error('This room changed. Reopen its settings to load the latest values.')
          await channelAction(server, {
            kind: 'edit',
            channel,
            fields: checked,
            ...(slowMode === saved.slowModeSeconds ? {} : { slowModeSeconds: slowMode }),
          })
          setSaved({ ...checked, slowModeSeconds: slowMode })
          setConfirmed(true)
        }, slowMode === saved.slowModeSeconds)
      }}
    >
      <fieldset className="room-fields" disabled={busy}>
        <label>
          Name
          <input
            required
            value={fields.name}
            onChange={(e) => setFields({ ...fields, name: e.target.value })}
          />
        </label>
        <label>
          Topic
          <textarea
            rows={2}
            value={fields.topic}
            onChange={(e) => setFields({ ...fields, topic: e.target.value })}
          />
        </label>
        {room.kind === 3 && (
          <>
            <div className="room-pair">
              <label>
                Voice profile
                <select
                  value={fields.profile}
                  onChange={(e) =>
                    setFields({ ...fields, profile: Number(e.target.value), bitrate: null })
                  }
                >
                  {data.profiles.map((profile) => (
                    <option key={profile.id} value={profile.id}>
                      {profile.name}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                User limit
                <input
                  type="number"
                  min={0}
                  max={99}
                  value={fields.userLimit ?? ''}
                  onChange={(e) =>
                    setFields({
                      ...fields,
                      userLimit: e.target.value === '' ? null : e.target.valueAsNumber,
                    })
                  }
                />
              </label>
            </div>
            <label>
              Bitrate (bits/s)
              <input
                type="number"
                aria-describedby="room-bitrate-hint"
                value={fields.bitrate ?? ''}
                onChange={(e) =>
                  setFields({
                    ...fields,
                    bitrate: e.target.value === '' ? null : e.target.valueAsNumber,
                  })
                }
              />
              <small id="room-bitrate-hint">Leave blank to use the voice profile default.</small>
            </label>
          </>
        )}
        <label>
          Slow mode
          <select
            value={slowMode}
            aria-label="Slow mode"
            aria-describedby="slow-mode-hint"
            onChange={(event) => setSlowMode(Number(event.target.value))}
          >
            <option value={0}>Off</option>
            <option value={5}>5 seconds</option>
            <option value={10}>10 seconds</option>
            <option value={30}>30 seconds</option>
            <option value={60}>1 minute</option>
            <option value={300}>5 minutes</option>
          </select>
          <small id="slow-mode-hint">
            Set the wait between messages for each member. People with Manage messages are exempt.
          </small>
        </label>
        {confirmed && <small role="status">Changes saved.</small>}
      </fieldset>
      <footer>
        <button
          type="button"
          className="button secondary room-delete"
          disabled={busy}
          onClick={remove}
        >
          Delete room…
        </button>
        <button className="button primary" disabled={busy}>
          Save changes
        </button>
      </footer>
    </form>
  )
}

function AccessForm({
  server,
  channel,
  data,
  rules,
  busy,
  run,
}: Location & { data: RoomSettingsSnapshot; rules: Override[]; busy: boolean; run: Run }) {
  const base = (id: string) =>
    rules.find((row) => row.roleId === id) ?? { roleId: id, allow: '0', deny: '0' }
  const [rule, setRule] = useState(() => base(data.roles[0]?.[0] ?? ''))
  const bits = data.channel.kind === 3 ? ([9, 13, 14, 15] as const) : ([9, 10, 11] as const)
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault()
        void run(async () => {
          const before = base(rule.roleId)
          const latest = (await roleOverrides(server, channel)).find(
            (row) => row.roleId === rule.roleId,
          )
          if ((latest?.allow ?? '0') !== before.allow || (latest?.deny ?? '0') !== before.deny)
            throw new Error('Access changed. Reopen this section to load the latest rules.')
          await roleAction(server, {
            kind: 'override',
            channel,
            role: rule.roleId,
            allow: rule.allow,
            deny: rule.deny,
          })
        })
      }}
    >
      <fieldset className="room-fields" disabled={busy || !rule.roleId}>
        <label>
          Role
          <select value={rule.roleId} onChange={(e) => setRule(base(e.target.value))}>
            {data.roles.map(([id, name]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <div className="room-rules">
          {bits.map((bit) => (
            <label key={bit}>
              {permissions[bit][0]}
              <select
                value={overrideValue(rule, bit)}
                onChange={(e) => setRule(setOverride(rule, bit, e.target.value))}
              >
                <option value="inherit">Inherit</option>
                <option value="allow">Allow</option>
                <option value="deny">Deny</option>
              </select>
            </label>
          ))}
        </div>
      </fieldset>
      <footer>
        <button className="button primary" disabled={busy || !rule.roleId}>
          Save access
        </button>
      </footer>
    </form>
  )
}

function AdminList({
  server,
  channel,
  members,
  busy,
  run,
  invitations = false,
}: Location & { members: MemberView[]; busy: boolean; run: Run; invitations?: boolean }) {
  const [access, setAccess] = useState<{ invited: string[]; administrators: string[] }>()
  const ids = access?.invited
  const [user, setUser] = useState('')
  const [error, setError] = useState('')
  useEffect(() => {
    let current = true
    const request = invitations
      ? roomAccess(server, channel)
      : roomAdmins(server, channel).then((invited) => ({ invited, administrators: [] }))
    void request
      .then((rows) => {
        if (current) setAccess(rows)
      })
      .catch((cause) => {
        if (current) setError(errorText(cause))
      })
    return () => {
      current = false
    }
  }, [server, channel, invitations])
  const names = new Map(
    members.map((m) => [m.id, m.displayName ? `${m.displayName} (@${m.username})` : m.username]),
  )
  const memberName = (id: string) => names.get(id) ?? id
  const admitted = new Set([...(ids ?? []), ...(access?.administrators ?? [])])
  const change = (id: string, appointed: boolean) =>
    void run(async () => {
      if (invitations) {
        await channelAction(server, {
          kind: 'setInvitation',
          channel,
          user: id,
          invited: appointed,
        })
        setAccess(await roomAccess(server, channel))
      } else {
        await channelAction(server, { kind: 'setAdmin', channel, user: id, appointed })
        setAccess({ invited: await roomAdmins(server, channel), administrators: [] })
      }
      setUser('')
    }, false)
  if (!ids)
    return (
      <p className="room-message" role={error ? 'alert' : 'status'}>
        {error || (invitations ? 'Loading room access…' : 'Loading room admins…')}
      </p>
    )
  return (
    <div className={`room-fields room-admin-list${invitations ? ' room-invitations' : ''}`}>
      {invitations && (
        <header className="invite-heading">
          <h3>Invited members</h3>
          <p>Inviting a server member adds this room to their channel list immediately.</p>
        </header>
      )}
      <div className="room-appoint">
        <label>
          Member
          <select value={user} disabled={busy} onChange={(e) => setUser(e.target.value)}>
            <option value="">Choose a member</option>
            {members
              .filter((member) => !member.bot && !admitted.has(member.id))
              .sort((a, b) => memberName(a.id).localeCompare(memberName(b.id)))
              .map((member) => (
                <option key={member.id} value={member.id}>
                  {memberName(member.id)}
                </option>
              ))}
          </select>
        </label>
        <button
          className="button secondary"
          disabled={!user || busy}
          onClick={() => change(user, true)}
        >
          {invitations ? 'Invite to room' : 'Appoint'}
        </button>
      </div>
      {!invitations && <h3>Room admins</h3>}
      {ids.length ? (
        <ul>
          {[...ids]
            .sort((a, b) => memberName(a).localeCompare(memberName(b)))
            .map((id) => (
              <li key={id}>
                <span>{memberName(id)}</span>
                <button
                  className="button secondary"
                  aria-label={`Remove ${memberName(id)}`}
                  disabled={busy}
                  onClick={() => change(id, false)}
                >
                  Remove
                </button>
              </li>
            ))}
        </ul>
      ) : (
        <p>{invitations ? 'No invited members yet.' : 'No appointed room admins.'}</p>
      )}
      {invitations && (
        <small>
          Room admins and server administrators already have access.
          <br />
          {access?.administrators.map(memberName).sort().join(', ')}
        </small>
      )}
    </div>
  )
}
