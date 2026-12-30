import { useState } from 'react'
import type { AdminRole } from '../../lib/generated/AdminRole'
import type { RoleSnapshot } from '../../lib/generated/RoleSnapshot'
import {
  has,
  heldPermissions,
  memberName,
  permissions,
  roleCount,
  toggle,
  type Editor,
} from './roles'
import { Back, RoleFooter, RoleHeading, RoleNote } from './RoleControls'

type StartingPoint = 'Custom' | 'Moderator'
type Draft = { name: string; color: string; mask: string }
const kickBit = 5

function offered(bit: number, data: RoleSnapshot) {
  if (bit === 19) return !!data.supportsRoomAdmin
  if (bit === 20 || bit === 21) return !!data.supportsCustomEmoji
  if (bit === 22) return !!data.supportsReactions
  if (bit === 24) return !!data.supportsApps
  return true
}

const fields = (role: AdminRole) => ({
  name: role.name,
  color: role.color,
  permissions: role.permissions,
})
const defaults = (role?: AdminRole) => ({
  name: role?.name ?? '',
  color: role?.color == null ? '' : '#' + role.color.toString(16).padStart(6, '0'),
  mask: role?.permissions ?? '0',
})
const groups = ['Moderation', 'Server', 'Text and voice']
const first = [5, 23, 24, 4]
const order = [...first, ...permissions.map((_, i) => i).filter((i) => !first.includes(i))]

export function RoleEditor({
  role,
  own,
  editor,
  remove,
}: {
  role?: AdminRole
  own: string
  editor: Editor
  remove: () => void
}) {
  const { data, busy, paused, dirty, updateDirty, save, close } = editor
  const [original, setOriginal] = useState<AdminRole>()
  const [starting, setStarting] = useState<StartingPoint>('Custom')
  const [drafts, setDrafts] = useState<Partial<Record<StartingPoint, Draft>>>({})
  const base = original ?? role
  const initial = defaults(base)
  const { name, color, mask } =
    drafts[starting] ??
    (starting === 'Moderator'
      ? { name: 'Moderator', color: '', mask: toggle('0', kickBit, true) }
      : initial)
  function update(changes: Partial<Draft>) {
    const next = { name, color, mask, ...changes }
    const changed =
      next.name !== initial.name || next.color !== initial.color || next.mask !== initial.mask
    setOriginal(changed ? base : undefined)
    setDrafts({ ...drafts, [starting]: changed ? next : undefined })
    updateDirty(changed || !base)
  }
  const held = heldPermissions(data, own)
  const grantable = held | BigInt(initial.mask)
  const invalidGrant = !data.administrator && (BigInt(mask) & ~grantable) !== 0n
  const stale =
    original &&
    (!role ||
      role.name !== original.name ||
      role.color !== original.color ||
      role.permissions !== original.permissions ||
      role.position !== original.position ||
      !role.editable)
  const disabled =
    busy ||
    !data.manageRoles ||
    stale ||
    editor.conflict ||
    (base ? !role?.editable : data.createPosition === null)
  const members = base
    ? data.members.filter((m) => base.isDefault || m.roleIds.includes(base.id))
    : []
  const changes = permissions.flatMap(([label], bit) =>
    has(mask, bit) === has(initial.mask, bit)
      ? []
      : [
          has(mask, bit)
            ? 'Add ' + label + ' to ' + initial.name
            : 'Remove ' + label + ' from ' + initial.name,
        ],
  )
  if (name !== initial.name) changes.push('Rename to ' + name)
  if (color !== initial.color) changes.push('Change role color')
  const affected =
    members.length === 1
      ? memberName(members[0]!.name) + ' has this role.'
      : members.length + ' members have this role.'
  if (base && !base.editable && !dirty)
    return (
      <div className="role-detail">
        <div className="role-scroll">
          <RoleHeading title={base.name} detail="Protected role" />
          <RoleNote title="You can’t edit this role">
            You can only edit roles below your highest role. Ask a higher-ranked admin for help.
          </RoleNote>
        </div>
        <Back disabled={paused} onClick={close}>
          Back to roles
        </Back>
      </div>
    )
  const identity = (
    <div className="role-identity">
      <label>
        Name
        <input
          required
          maxLength={100}
          value={name}
          readOnly={paused}
          onChange={(e) => update({ name: e.target.value })}
        />
      </label>
      <label>
        Role color
        <input
          type="color"
          value={color || '#94a3b8'}
          disabled={paused}
          onChange={(e) => update({ color: e.target.value })}
        />
      </label>
      <label>
        <input
          type="checkbox"
          checked={!color}
          disabled={paused || (!data.supportsV2 && !!base)}
          onChange={(e) => update({ color: e.target.checked ? '' : '#94a3b8' })}
        />
        Use default color
      </label>
    </div>
  )
  const index = data.roles.findIndex((r) => r.id === base?.id)
  return (
    <form
      className="role-detail"
      onSubmit={(e) => {
        e.preventDefault()
        if (disabled || invalidGrant || !name.trim() || (base && !dirty)) return
        const value = {
          name: name.trim(),
          color: color ? parseInt(color.slice(1), 16) : null,
          permissions: mask,
        }
        void save(
          base
            ? { kind: 'edit', role: base.id, fields: value, expected: fields(base) }
            : { kind: 'create', fields: value },
        )
      }}
    >
      <div className="role-scroll">
        <RoleHeading
          title={base?.name ?? 'Create role'}
          detail={
            base
              ? 'Role permissions · ' + roleCount(members.length)
              : 'Choose the permissions this role adds.'
          }
        />
        <fieldset className="role-fields" disabled={disabled && !paused}>
          {!base && (
            <>
              <fieldset>
                <legend>Starting point</legend>
                <div className="role-options">
                  {(['Custom', 'Moderator'] as const).map((choice) => (
                    <label key={choice}>
                      <input
                        type="radio"
                        name="role-start"
                        checked={choice === starting}
                        disabled={
                          paused ||
                          (choice === 'Moderator' &&
                            !data.administrator &&
                            !has(held.toString(), kickBit))
                        }
                        onChange={() => {
                          setStarting(choice)
                          updateDirty(true)
                        }}
                      />
                      <span>{choice}</span>
                    </label>
                  ))}
                </div>
              </fieldset>
              {starting === 'Moderator' && (
                <p>
                  Starts with Kick members only. Banning members and managing channels are separate
                  permissions.
                </p>
              )}
              {identity}
            </>
          )}
          {groups.map((group) => (
            <fieldset key={group} className="role-choices" aria-label={group}>
              {group !== 'Moderation' && <legend>{group}</legend>}
              {order.map((bit) => {
                const [label, section, hint] = permissions[bit]!
                if (group !== section || !offered(bit, data)) return null
                const locked =
                  !data.administrator && !has(grantable.toString(), bit) && !has(mask, bit)
                return (
                  <label key={bit}>
                    <input
                      type="checkbox"
                      checked={has(mask, bit)}
                      disabled={paused || locked}
                      onChange={(e) => update({ mask: toggle(mask, bit, e.target.checked) })}
                    />
                    <span>
                      {label}
                      <small>{locked ? 'You can’t grant permissions you don’t have.' : hint}</small>
                    </span>
                  </label>
                )
              })}
            </fieldset>
          ))}
          {base && (
            <>
              {identity}
              {members.length > 0 && <p>Members · {members.map((m) => m.name).join(', ')}</p>}
              <div className="role-actions">
                <button
                  type="button"
                  className="button secondary"
                  aria-label={'Move ' + base.name + ' up'}
                  disabled={paused || dirty || !data.supportsV2 || !data.roles[index - 1]?.editable}
                  onClick={() =>
                    void save({ kind: 'move', role: base.id, before: data.roles[index - 1]!.id })
                  }
                >
                  Move up
                </button>
                <button
                  type="button"
                  className="button secondary"
                  aria-label={'Move ' + base.name + ' down'}
                  disabled={
                    paused ||
                    dirty ||
                    !data.supportsV2 ||
                    !data.roles[index + 1]?.editable ||
                    (index + 2 < data.roles.length && !data.roles[index + 2]?.editable)
                  }
                  onClick={() =>
                    void save({
                      kind: 'move',
                      role: base.id,
                      before: data.roles[index + 2]?.id ?? null,
                    })
                  }
                >
                  Move down
                </button>
                <button
                  type="button"
                  className="button secondary"
                  aria-label={'Delete ' + base.name}
                  disabled={paused || dirty || base.isDefault}
                  onClick={remove}
                >
                  Delete role
                </button>
              </div>
            </>
          )}
        </fieldset>
      </div>
      <RoleFooter
        editor={editor}
        done="Back to roles"
        create={!base}
        disabled={disabled || invalidGrant || !name.trim()}
        stale={stale ? 'This role changed on the server. Reload before saving.' : ''}
        summary={
          invalidGrant
            ? 'You can’t grant permissions you don’t have.'
            : !base
              ? null
              : dirty
                ? changes.join('. ') + '. ' + affected
                : 'Scroll for more permissions'
        }
      />
    </form>
  )
}
