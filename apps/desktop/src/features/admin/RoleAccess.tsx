import { useEffect, useState } from 'react'
import type { AdminRole } from '../../lib/generated/AdminRole'
import type { RoleMember } from '../../lib/generated/RoleMember'
import type { ChannelView } from '../../lib/generated/ChannelView'
import { errorText } from '../chat/api'
import { has, permissions, roleAccess, type Access } from './roles'

function describe(mask: string, channel?: ChannelView) {
  if (has(mask, 0)) return 'Full access, including private channels.'
  if (!channel) {
    return (
      permissions
        .filter(([, group], bit) => group !== 'Text and voice' && bit !== 4 && has(mask, bit))
        .map(([name]) => name)
        .join(', ') || 'No server-wide permissions.'
    )
  }
  if (!has(mask, 9)) return 'Hidden by channel permissions.'
  const actions = ['Read']
  if (has(mask, 10)) actions.push('post')
  if (has(mask, 10) && has(mask, 11)) actions.push('upload')
  if (has(mask, 10) && has(mask, 12)) actions.push('mention everyone')
  if (has(mask, 22)) actions.push('react')
  if (has(mask, 4)) actions.push('delete messages', 'skip slow mode')
  if (channel.kind === 3 && has(mask, 13)) {
    actions.push('join voice')
    if (has(mask, 14)) actions.push('speak')
    if (has(mask, 15)) actions.push('share')
  }
  return actions.join(', ')
}

export function RoleAccess({
  server,
  member,
  selected,
  channels,
  dirty,
  back,
}: {
  server: string
  member: RoleMember
  selected: AdminRole[]
  channels: ChannelView[]
  dirty: boolean
  back: () => void
}) {
  const [result, setResult] = useState<{ selected: AdminRole[]; access?: Access; error?: string }>()
  const { access, error } = result?.selected === selected ? result : {}
  useEffect(() => {
    let active = true
    const roles = selected.filter((role) => !role.isDefault).map((role) => role.id)
    roleAccess(server, member.id, roles)
      .then((access) => {
        if (active) setResult({ selected, access })
      })
      .catch((e) => {
        if (active) setResult({ selected, error: errorText(e) })
      })
    return () => {
      active = false
    }
  }, [member.id, selected, server])
  return (
    <div className="role-review">
      <h3>
        {member.name}’s access{dirty ? ' after saving' : ''}
      </h3>
      <p>
        {selected
          .map((role) => role.name)
          .reverse()
          .join(' + ')}{' '}
        · Includes channel overrides
      </p>
      {error ? (
        <p role="alert">{error}</p>
      ) : !access ? (
        <p role="status">Checking access…</p>
      ) : (
        <dl>
          <div>
            <dt>Server</dt>
            <dd>{describe(access.server)}</dd>
          </div>
          {channels.map((channel) => {
            const mask = access.channels[channel.id]
            return mask === undefined ? null : (
              <div key={channel.id}>
                <dt>
                  {channel.kind === 2 ? '#' : ''}
                  {channel.name}
                </dt>
                <dd>{describe(mask, channel)}</dd>
              </div>
            )
          })}
        </dl>
      )}
      <div className="role-footer">
        <button type="button" autoFocus className="button secondary" onClick={back}>
          Back to {member.name}
        </button>
      </div>
    </div>
  )
}

export function ModReview({
  create,
  disabled,
  apply,
  cancel,
}: {
  create: boolean
  disabled: boolean
  apply: () => void
  cancel: () => void
}) {
  return (
    <div className="role-review">
      <h3>{create ? 'Create Mod?' : 'Mod'}</h3>
      <p>
        {create
          ? 'Creates an unassigned role. Existing roles and grants stay the same.'
          : 'Members keep permissions from their other roles.'}
      </p>
      <dl>
        <div>
          <dt>Members</dt>
          <dd>Kick, time out and mute lower-ranked members.</dd>
        </div>
        <div>
          <dt>Voice</dt>
          <dd>Move peers or lower ranks past Connect and room limits.</dd>
        </div>
        <div>
          <dt>Chat</dt>
          <dd>Delete others’ messages and skip slow mode where allowed.</dd>
        </div>
        <div>
          <dt>Limits</dt>
          <dd>No bans, server management or private channel bypass.</dd>
        </div>
      </dl>
      <div className="role-footer">
        <button type="button" autoFocus className="button secondary" onClick={cancel}>
          Cancel
        </button>
        <button type="button" className="button primary" disabled={disabled} onClick={apply}>
          {create ? 'Create Mod' : 'Member roles'}
        </button>
      </div>
    </div>
  )
}
