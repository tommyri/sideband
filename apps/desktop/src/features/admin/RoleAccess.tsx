import { useState } from 'react'
import type { AdminRole } from '../../lib/generated/AdminRole'
import type { RoleMember } from '../../lib/generated/RoleMember'
import type { ChannelView } from '../../lib/generated/ChannelView'
import { channelName, has, memberName, permissions, type Access } from './roles'
import { Back, MemberAvatar, RoleHeading, RoleNote } from './RoleControls'

function reason(access: Access, channel: ChannelView, selected: AdminRole[], bit: number) {
  const { administrator, rules } = access.reasons[channel.id]!
  if (administrator) return 'Administrator grants full access, including private channels.'
  const applicable = rules.filter((rule) => has(rule.allow, bit) || has(rule.deny, bit))
  const name = (id: string) => selected.find((r) => r.id === id)?.name ?? 'A role'
  const label = permissions[bit]![0]
  const winner = applicable.at(-1)
  const base = selected.find((r) => has(r.permissions, bit))
  if ((winner ? has(winner.allow, bit) : !!base) !== has(access.channels[channel.id]!, bit))
    return 'This account’s effective permissions differ from its roles.'
  if (winner) {
    const lower = applicable
      .slice()
      .reverse()
      .find((rule) => has(rule.allow, bit) !== has(winner.allow, bit))
    const verdict = has(winner.allow, bit) ? 'allows' : 'denies'
    return (
      name(winner.roleId) +
      ' ' +
      verdict +
      ' “' +
      label +
      '” here.' +
      (lower ? ' It takes priority over ' + name(lower.roleId) + '.' : '')
    )
  }
  return base
    ? base.name + ' grants “' + label + '”. No channel rule changes it.'
    : 'No role grants “' + label + '” here.'
}

function AccessDetails({
  access,
  channel,
  selected,
  name,
}: {
  access: Access
  channel: ChannelView
  selected: AdminRole[]
  name: string
}) {
  const after = access.channels[channel.id]
  const before = access.current[channel.id]
  const explanation = access.reasons[channel.id]
  if (after === undefined || before === undefined || !explanation)
    return <p role="alert">Access details are unavailable for this channel.</p>
  if (explanation.inviteRequired)
    return (
      <RoleNote title={name + ' needs an invitation'}>
        Roles won’t open this invite-only room. Use Room settings → Access to invite {name}.
      </RoleNote>
    )
  const visible = has(after, 9)
  const checks: [number, string, string][] = [[9, 'Can view', 'Hidden']]
  if (visible) checks.push([10, 'Can post', 'Can’t post'])
  if (visible && channel.kind === 3) {
    checks.push([13, 'Can join voice', 'Can’t join voice'])
    if (has(after, 13))
      checks.push([14, 'Can speak', 'Can’t speak'], [15, 'Can share', 'Can’t share'])
  }
  if (visible) {
    checks.push([4, 'Can manage messages', 'Can’t manage messages'])
    if (has(after, 10))
      checks.push(
        [11, 'Can attach files', 'Can’t attach files'],
        [12, 'Can mention everyone', 'Can’t mention everyone'],
      )
    if (has(after, 22) || has(before, 22)) checks.push([22, 'Can react', 'Can’t react'])
  }
  const allowed = (mask: string, bit: number) =>
    has(mask, 9) &&
    has(mask, bit) &&
    ((bit !== 14 && bit !== 15) || has(mask, 13)) &&
    ((bit !== 11 && bit !== 12) || has(mask, 10))
  const changed = (bit: number) => allowed(before, bit) !== allowed(after, bit)
  const results = checks.map(([bit, yes, no]) => {
    const now = allowed(after, bit)
    return {
      bit,
      title: (changed(bit) ? (now ? no : yes) + ' → ' : '') + (now ? yes : no),
      description: reason(access, channel, selected, bit),
    }
  })
  const first = results.find((r) => changed(r.bit)) ?? results[0]!
  const server = permissions
    .filter(([, group], bit) => group !== 'Text and voice' && bit !== 4 && has(access.server, bit))
    .map(([label]) => label)
  return (
    <>
      <RoleNote title={first.title}>{first.description}</RoleNote>
      {!visible && (
        <p>Can’t post{channel.kind === 3 ? ' or join voice' : ''} in a hidden channel.</p>
      )}
      {results
        .filter((r) => r !== first)
        .map((r) => (
          <p key={r.bit}>
            <strong>{r.title}</strong> · {r.description}
          </p>
        ))}
      {server.length > 0 && (
        <p>
          <strong>Server</strong> · {server.join(', ')}
        </p>
      )}
    </>
  )
}

export function RoleAccess({
  server,
  member,
  avatar,
  selected,
  channels,
  dirty,
  back,
  access,
  error,
  fixed,
}: {
  server: string
  member: RoleMember
  avatar?: string
  selected: AdminRole[]
  channels: ChannelView[]
  dirty: boolean
  back: () => void
  access?: Access
  error?: string
  fixed?: ChannelView
}) {
  const [id, setId] = useState('')
  const name = memberName(member.name)
  const available = channels.filter(
    (c) => c.kind !== 1 && (!access || access.channels[c.id] !== undefined),
  )
  const channel =
    fixed ??
    available.find((c) => c.id === id) ??
    available.find((c) => access?.current[c.id] !== access?.channels[c.id]) ??
    available[0]
  return (
    <div className="role-detail">
      <div className="role-scroll">
        <RoleHeading
          title={name + '’s access'}
          detail={[
            dirty ? 'After saving' : 'Saved roles',
            fixed && channelName(fixed),
            selected.map((r) => r.name).join(' and '),
          ]
            .filter(Boolean)
            .join(' · ')}
        >
          <MemberAvatar server={server} member={member} avatar={avatar} />
        </RoleHeading>
        {!fixed && channel && (
          <select
            autoFocus
            aria-label="Channel"
            value={channel.id}
            onChange={(e) => setId(e.target.value)}
          >
            {available.map((c) => (
              <option key={c.id} value={c.id}>
                {channelName(c)}
              </option>
            ))}
          </select>
        )}
        {error ? (
          <p role="alert">{error}</p>
        ) : !access ? (
          <p role="status">Checking access…</p>
        ) : channel ? (
          <AccessDetails access={access} channel={channel} selected={selected} name={name} />
        ) : (
          <p>No visible channels to check.</p>
        )}
      </div>
      <Back autoFocus={!!fixed || !channel} onClick={back}>
        Back to {fixed ? channelName(fixed) : name}
      </Back>
    </div>
  )
}

export function ModReview({
  disabled,
  busy,
  apply,
  cancel,
}: {
  disabled: boolean
  busy: boolean
  apply: () => void
  cancel: () => void
}) {
  return (
    <div className="role-detail">
      <div className="role-scroll">
        <RoleHeading title="Create Mod?" detail="Optional role for this server" />
        <RoleNote title="Chat and voice moderation">
          Kick, time out, delete and pin messages, skip slow mode, mute and move people in voice.
        </RoleNote>
        <p>No bans or server management. Nobody gets this role until you assign it.</p>
      </div>
      <div className="role-footer">
        <button type="button" className="button secondary" disabled={busy} onClick={cancel}>
          Cancel
        </button>
        <button type="button" className="button primary" disabled={disabled} onClick={apply}>
          Create Mod
        </button>
      </div>
    </div>
  )
}
