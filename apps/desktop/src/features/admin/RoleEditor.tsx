import { useState } from 'react'
import type { AdminRole } from '../../lib/generated/AdminRole'
import type { RoleSnapshot } from '../../lib/generated/RoleSnapshot'
import type { RoleAction } from '../../lib/generated/RoleAction'
import { has, permissions, toggle } from './roles'
type StartingPoint = 'Custom' | 'Moderator'
type Draft = { name: string; color: string; mask: string }
const kickBit = 5

// Rows for permissions the server knows: an older server refuses unknown bits.
function offered(bit: number, data: RoleSnapshot) {
  if (bit === 19) return !!data.supportsRoomAdmin
  if (bit === 20 || bit === 21) return !!data.supportsCustomEmoji
  if (bit === 22) return !!data.supportsReactions
  return true
}

export function RoleEditor({
  original,
  own,
  data,
  busy,
  save,
  cancel,
}: {
  original: AdminRole | null
  own: string
  data: RoleSnapshot
  busy: boolean
  save: (action: RoleAction) => Promise<void>
  cancel: () => void
}) {
  const [startingPoint, setStartingPoint] = useState<StartingPoint>('Custom')
  const [drafts, setDrafts] = useState<Record<StartingPoint, Draft>>({
    Custom: {
      name: original?.name ?? '',
      color: original?.color == null ? '' : `#${original.color.toString(16).padStart(6, '0')}`,
      mask: original?.permissions ?? '0',
    },
    Moderator: { name: 'Moderator', color: '', mask: toggle('0', kickBit, true) },
  })
  const { name, color, mask } = drafts[startingPoint]
  function update(fields: Partial<Draft>) {
    setDrafts((previous) => ({
      ...previous,
      [startingPoint]: { ...previous[startingPoint], ...fields },
    }))
  }
  const assigned = data.members.find((m) => m.id === own)?.roleIds ?? []
  const held = data.roles
    .filter((r) => r.isDefault || assigned.includes(r.id))
    .reduce((bits, r) => bits | BigInt(r.permissions), 0n)
  const grantable = held | BigInt(original?.permissions ?? '0')
  const canGrantKick = data.administrator || has(held.toString(), kickBit)
  const invalidGrant = !data.administrator && (BigInt(mask) & ~grantable) !== 0n
  const current = data.roles.find((r) => r.id === original?.id)
  const stale =
    !!original &&
    (!current ||
      ['name', 'color', 'permissions'].some(
        (k) => current[k as keyof AdminRole] !== original[k as keyof AdminRole],
      ))
  const disabled =
    busy ||
    !data.manageRoles ||
    (!!original && !current?.editable) ||
    stale ||
    (!original && data.createPosition === null)
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault()
        if (disabled || invalidGrant || !name.trim()) return
        const fields = {
          name: name.trim(),
          color: color ? parseInt(color.slice(1), 16) : null,
          permissions: mask,
        }
        void save(
          original ? { kind: 'edit', role: original.id, fields } : { kind: 'create', fields },
        )
      }}
    >
      <h3>{original ? `Edit ${original.name}` : 'Create role'}</h3>
      {stale && (
        <p role="alert">This role changed on the server. Cancel and reopen it before saving.</p>
      )}
      <fieldset disabled={disabled} className="role-fields">
        {!original && (
          <div className="role-start">
            <fieldset>
              <legend>Starting point</legend>
              <div className="role-start-options">
                {(['Custom', 'Moderator'] as const).map((choice) => (
                  <label key={choice}>
                    <input
                      type="radio"
                      name="role-start"
                      value={choice}
                      checked={startingPoint === choice}
                      disabled={choice === 'Moderator' && !canGrantKick}
                      onChange={() => setStartingPoint(choice)}
                    />
                    <span>{choice}</span>
                  </label>
                ))}
              </div>
            </fieldset>
            <p>
              {startingPoint === 'Moderator'
                ? 'Starts with Kick members only. They can disconnect a lower-ranked member, who can join again.'
                : 'Choose the permissions this role adds.'}
            </p>
            <p>
              Ban members and Manage channels are separate permissions. To manage just one room,
              appoint a room admin in its settings.
            </p>
          </div>
        )}
        <label>
          Name
          <input
            required
            maxLength={100}
            value={name}
            onChange={(e) => update({ name: e.target.value })}
          />
        </label>
        <label>
          Role color
          <input
            type="color"
            value={color || '#94a3b8'}
            onChange={(e) => update({ color: e.target.value })}
          />
        </label>
        <label>
          <input
            type="checkbox"
            checked={!color}
            disabled={!data.supportsV2 && !!original}
            onChange={(e) => update({ color: e.target.checked ? '' : '#94a3b8' })}
          />
          Use default color
        </label>
        {['Server', 'Moderation', 'Text and voice'].map((group) => (
          <fieldset key={group}>
            <legend>{group}</legend>
            {permissions.map(
              ([label, section, hint], bit) =>
                section === group &&
                offered(bit, data) && (
                  <label className="permission-choice" key={label}>
                    <input
                      type="checkbox"
                      checked={has(mask, bit)}
                      disabled={
                        !data.administrator && !has(grantable.toString(), bit) && !has(mask, bit)
                      }
                      onChange={(e) => update({ mask: toggle(mask, bit, e.target.checked) })}
                    />
                    <span>
                      {label}
                      <small>{hint}</small>
                    </span>
                  </label>
                ),
            )}
          </fieldset>
        ))}
        {has(mask, 0) && (
          <p role="note">
            Administrator grants unrestricted access, including access to every guild channel.
          </p>
        )}
      </fieldset>
      <div className="role-editor-actions">
        <button
          className="button primary"
          disabled={disabled || invalidGrant || !name.trim() || [...name.trim()].length > 100}
        >
          Save role
        </button>
        <button type="button" className="button secondary" disabled={busy} onClick={cancel}>
          Cancel
        </button>
      </div>
    </form>
  )
}
