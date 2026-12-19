import { useMemo, useState } from 'react'
import type { RoleMember } from '../../lib/generated/RoleMember'
import type { RoleSnapshot } from '../../lib/generated/RoleSnapshot'
import type { RoleAction } from '../../lib/generated/RoleAction'
import type { ChannelView } from '../../lib/generated/ChannelView'
import { modMask, roleDescription } from './roles'
import { RoleAccess } from './RoleAccess'

export function MemberRoles({
  original,
  baseline,
  data,
  server,
  channels,
  own,
  busy,
  save,
  cancel,
  all,
  saved,
  updateDirty,
}: {
  original: RoleMember
  baseline: RoleSnapshot['roles']
  data: RoleSnapshot
  server: string
  channels: ChannelView[]
  own: string
  busy: boolean
  save: (action: RoleAction) => Promise<void>
  cancel: () => void
  all: () => void
  saved: boolean
  updateDirty: (dirty: boolean) => void
}) {
  const [roles, setRoles] = useState(original.roleIds)
  const [checking, setChecking] = useState(false)
  const current = data.members.find((m) => m.id === original.id)
  const stale =
    !current ||
    [...current.roleIds].sort().join() !== [...original.roleIds].sort().join() ||
    baseline.some((role) => {
      if (!role.isDefault && !roles.includes(role.id) && !original.roleIds.includes(role.id))
        return false
      const now = data.roles.find((r) => r.id === role.id)
      return (
        !now ||
        now.permissions !== role.permissions ||
        now.position !== role.position ||
        now.name !== role.name
      )
    })
  const disabled = busy || stale || !current?.editable || !data.manageRoles
  const selected = useMemo(
    () => data.roles.filter((r) => r.isDefault || roles.includes(r.id)),
    [data.roles, roles],
  )
  const changed = (ids: string[]) =>
    ids.length !== original.roleIds.length || ids.some((id) => !original.roleIds.includes(id))
  const dirty = changed(roles)
  const mod = selected.find((r) => !r.isDefault && r.permissions === modMask)
  const held = data.members.find((m) => m.id === own)?.roleIds ?? []
  const grantable = data.roles
    .filter((r) => r.isDefault || held.includes(r.id))
    .reduce((mask, r) => mask | BigInt(r.permissions), 0n)
  if (checking && !stale)
    return (
      <RoleAccess
        member={original}
        server={server}
        channels={channels}
        selected={selected}
        back={() => setChecking(false)}
        dirty={dirty}
      />
    )
  return (
    <form
      className="role-assignment"
      onSubmit={(e) => {
        e.preventDefault()
        if (!disabled && dirty) void save({ kind: 'assign', member: original.id, roles })
      }}
    >
      <div className="role-member-heading">
        <h3>{original.name}</h3>
        <button type="button" className="button secondary" disabled={busy} onClick={all}>
          All roles
        </button>
      </div>
      {stale ? (
        <p role="alert">Assignments changed. Cancel and reopen this member.</p>
      ) : saved && !dirty ? (
        <p role="status">Roles saved for {original.name}.</p>
      ) : (
        <p>Review {original.name}’s access before saving.</p>
      )}
      {own === original.id && (
        <p role="note">Changing your own roles can remove your administrative access.</p>
      )}
      <fieldset disabled={disabled}>
        {data.roles.map((r) => {
          const checked = r.isDefault || roles.includes(r.id)
          const locked =
            !r.editable ||
            (!data.administrator &&
              !original.roleIds.includes(r.id) &&
              (BigInt(r.permissions) & ~grantable) !== 0n)
          return (
            <label key={r.id}>
              <input
                type="checkbox"
                aria-label={
                  r.name +
                  (r.isDefault ? ' (everyone, always applied)' : locked ? ' (protected)' : '')
                }
                checked={checked}
                disabled={r.isDefault || locked}
                onChange={(e) => {
                  const next = e.target.checked
                    ? [...roles, r.id]
                    : roles.filter((id) => id !== r.id)
                  setRoles(next)
                  updateDirty(changed(next))
                }}
              />
              <strong>{r.name}</strong>
              <span>
                {r.isDefault
                  ? 'Automatic for everyone on this server.'
                  : roleDescription(r.permissions)}
              </span>
            </label>
          )
        })}
      </fieldset>
      <div className="role-check">
        <small>
          {mod
            ? `${mod.name} can move peers into full rooms and skip slow mode. This role adds no bans or private channel bypass.`
            : selected.length === 1
              ? 'Only the automatic role applies.'
              : selected.map((r) => r.name).join(' + ')}
        </small>
        <button
          type="button"
          className="button secondary"
          disabled={disabled}
          onClick={() => setChecking(true)}
        >
          Check access
        </button>
      </div>
      <div className="role-footer">
        <button type="button" className="button secondary" disabled={busy} onClick={cancel}>
          {dirty || stale ? 'Cancel' : 'Done'}
        </button>
        {dirty && (
          <button className="button primary" disabled={disabled}>
            Save assignments
          </button>
        )}
      </div>
    </form>
  )
}
