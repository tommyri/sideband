import { useState } from 'react'
import type { RoleMember } from '../../lib/generated/RoleMember'
import type { AdminRole } from '../../lib/generated/AdminRole'
import type { ChannelView } from '../../lib/generated/ChannelView'
import {
  channelName,
  has,
  heldPermissions,
  memberName,
  roleDescription,
  type Editor,
} from './roles'
import { RoleAccess } from './RoleAccess'
import { useRoleAccess } from './useRoleAccess'
import { Back, MemberAvatar, RoleFooter, RoleHeading, RoleNote } from './RoleControls'

type Draft = { baseline: AdminRole[]; expected: string[]; roles: string[] }
const same = (a: string[], b: string[]) => a.length === b.length && a.every((id) => b.includes(id))

export function MemberRoles({
  member,
  avatar,
  editor,
  server,
  channels,
  own,
}: {
  member: RoleMember
  avatar?: string
  editor: Editor
  server: string
  channels: ChannelView[]
  own: string
}) {
  const [draft, setDraft] = useState<Draft>()
  const [checking, setChecking] = useState<boolean>()
  const { data, busy, dirty, save, updateDirty } = editor
  const roles = draft?.roles ?? member.roleIds
  const expected = draft?.expected ?? member.roleIds
  const baseline = draft?.baseline ?? data.roles
  const name = memberName(member.name)
  const saved = baseline.filter((r) => r.isDefault || expected.includes(r.id))
  const selected = baseline.filter((r) => r.isDefault || roles.includes(r.id))
  const grantable = heldPermissions(data, own)
  const locked = (r: AdminRole) =>
    !r.editable ||
    (!data.administrator && !expected.includes(r.id) && (BigInt(r.permissions) & ~grantable) !== 0n)
  const stale =
    !!draft &&
    (!same(member.roleIds, expected) ||
      !member.editable ||
      !data.manageRoles ||
      baseline.some((r) => {
        if (!saved.includes(r) && !selected.includes(r)) return false
        const current = data.roles.find((now) => now.id === r.id)
        return (
          !current ||
          current.name !== r.name ||
          current.permissions !== r.permissions ||
          current.position !== r.position ||
          (roles.includes(r.id) !== expected.includes(r.id) && locked(current))
        )
      }))
  const disabled = busy || stale || editor.conflict || !member.editable || !data.manageRoles
  const preview = useRoleAccess(
    server,
    editor.snapshot,
    (checking || dirty) && !stale && !editor.conflict ? member : undefined,
    roles,
    undefined,
    editor.online,
  )
  if (checking && !stale && !editor.conflict)
    return (
      <RoleAccess
        {...preview}
        member={member}
        avatar={avatar}
        selected={selected}
        channels={channels}
        dirty={dirty}
        back={() => setChecking(false)}
        server={server}
      />
    )
  const changes = baseline
    .filter((r) => roles.includes(r.id) !== expected.includes(r.id))
    .map((r) => (roles.includes(r.id) ? 'Add ' : 'Remove ') + r.name)
  const { access } = preview
  const affected =
    access &&
    channels.find((c) => {
      const after = access.channels[c.id],
        before = access.current[c.id]
      return before !== undefined && after !== undefined && has(before, 9) !== has(after, 9)
    })
  if (access && affected)
    changes.push(
      name +
        (has(access.channels[affected.id]!, 9)
          ? ' will be able to see '
          : ' will lose access to ') +
        channelName(affected) +
        '.',
    )
  const protectedMember = !member.editable && !dirty
  const username = member.name.slice(name.length + 2, -1) || '@' + name
  return (
    <form
      className="role-detail"
      onSubmit={(e) => {
        e.preventDefault()
        if (dirty && !disabled)
          void save(
            { kind: 'assign', member: member.id, roles, expected },
            'Roles saved for ' + name + '.',
          )
      }}
    >
      <div className="role-scroll">
        <RoleHeading
          title={name}
          detail={username + ' · ' + saved.map((r) => r.name).join(' and ')}
        >
          <MemberAvatar server={server} member={member} avatar={avatar} />
        </RoleHeading>
        {protectedMember ? (
          <RoleNote title="Protected member">
            {own === member.id
              ? 'You can’t change your own roles.'
              : 'Only someone above ' + name + ' can change these roles.'}
          </RoleNote>
        ) : (
          own === member.id && (
            <p role="note">Changing your own roles can remove your administrative access.</p>
          )
        )}
        <fieldset className="role-choices" disabled={disabled}>
          {(protectedMember ? saved : baseline).map((r) => {
            const checked = r.isDefault || roles.includes(r.id)
            const protectedRole = locked(r)
            return (
              <label key={r.id}>
                <input
                  type="checkbox"
                  checked={checked}
                  disabled={r.isDefault || protectedRole}
                  aria-label={
                    r.name +
                    (r.isDefault
                      ? ' (everyone, always applied)'
                      : protectedRole
                        ? ' (protected)'
                        : '')
                  }
                  onChange={(e) => {
                    const next = e.target.checked
                      ? [...roles, r.id]
                      : roles.filter((id) => id !== r.id)
                    const changed = !same(next, expected)
                    setDraft(changed ? { baseline, expected, roles: next } : undefined)
                    updateDirty(changed)
                  }}
                />
                <span>
                  {r.name}
                  <small>
                    {r.isDefault
                      ? 'Automatic for everyone'
                      : !r.editable
                        ? 'Protected by your role level'
                        : protectedRole
                          ? 'You can’t grant permissions you don’t have.'
                          : roleDescription(r.permissions)}
                  </small>
                </span>
              </label>
            )
          })}
        </fieldset>
      </div>
      {protectedMember ? (
        <Back disabled={editor.paused} onClick={editor.close}>
          Back to members
        </Back>
      ) : (
        <RoleFooter
          editor={editor}
          disabled={disabled}
          stale={stale ? 'Roles changed on the server. Reload to review them.' : ''}
          returnFocus={checking === false}
          check={() => setChecking(true)}
          summary={dirty ? changes.join(' · ') : 'Select a role to change ' + name + '’s access.'}
        />
      )}
    </form>
  )
}
