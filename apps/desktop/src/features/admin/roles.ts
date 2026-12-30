import { invokeBridge } from '../../lib/tauri'
import type { RoleSnapshot } from '../../lib/generated/RoleSnapshot'
import type { MemberView } from '../../lib/generated/MemberView'
import type { RoleAction } from '../../lib/generated/RoleAction'
import type { RoleFields } from '../../lib/generated/RoleFields'
export type Override = { roleId: string; allow: string; deny: string }
export const roleSnapshot = (serverId: string) =>
  invokeBridge<RoleSnapshot>('role_admin_snapshot', { serverId })
export const roleAction = (serverId: string, action: RoleAction) =>
  invokeBridge<void>('role_admin_action', { serverId, action })
export type Proposal = Override & { channel: string }
export type Access = {
  server: string
  channels: Record<string, string>
  current: Record<string, string>
  reasons: Record<string, { inviteRequired: boolean; administrator: boolean; rules: Override[] }>
}
export const roleAccess = (
  serverId: string,
  member: string,
  roles: string[],
  proposed?: Proposal,
) => invokeBridge<Access>('role_access', { serverId, member, roles, proposed })
export const roleOverrides = (serverId: string, channel: string) =>
  invokeBridge<Override[]>('role_overrides', { serverId, channel })
// Each row's index is its permission bit (`crates/ss-core/src/permissions.rs`).
export const permissions = [
  ['Administrator', 'Server', 'Bypasses all permissions, channel overrides and role hierarchy.'],
  ['Manage server', 'Server', 'Manage server settings and webhooks.'],
  ['Manage channels', 'Server', 'Create, edit and delete channels across the server.'],
  ['Manage roles', 'Server', 'Edit and assign roles below your highest role.'],
  ['Manage messages', 'Moderation', 'Delete and pin messages. Skip slow mode.'],
  ['Kick members', 'Moderation', 'Remove a lower-ranked member from the server.'],
  ['Ban members', 'Moderation', 'Keep lower-ranked members from returning to the server.'],
  ['Mute members', 'Moderation', 'Server-mute lower-ranked members.'],
  ['Move members', 'Moderation', 'Move peers and lower ranks past Connect and room limits.'],
  ['View channel', 'Text and voice', 'See this channel.'],
  ['Send messages', 'Text and voice', 'Post messages; also requires View channel.'],
  [
    'Attach files',
    'Text and voice',
    'Attach uploads; also requires View channel and Send messages.',
  ],
  ['Mention everyone', 'Text and voice', 'Notify everyone; also requires Send messages.'],
  ['Connect', 'Text and voice', 'Join voice; also requires View channel.'],
  ['Speak', 'Text and voice', 'Send voice; also requires Connect and View channel.'],
  ['Stream', 'Text and voice', 'Share video; also requires Connect and View channel.'],
  ['Create invites', 'Server', 'Create server invitations.'],
  ['View audit log', 'Server', 'Read administrative activity.'],
  ['Change nickname', 'Server', 'Edit your own profile.'],
  ['Create channels', 'Server', 'Create text and voice rooms and manage the rooms you create.'],
  ['Create emoji', 'Server', 'Add custom emoji and remove the ones you added.'],
  ['Manage emoji', 'Server', 'Remove any custom emoji and change emoji limits.'],
  ['Add reactions', 'Text and voice', 'React to messages; also requires View channel.'],
  ['Time out members', 'Moderation', 'Temporarily restrict posting for lower-ranked members.'],
  ['Manage apps', 'Moderation', 'Install, set up, update and remove apps.'],
] as const
export const channelBits = [4, 9, 10, 11, 12, 13, 14, 15] as const
export const has = (mask: string, bit: number) => (BigInt(mask) & (1n << BigInt(bit))) !== 0n
export const toggle = (mask: string, bit: number, on: boolean) => {
  const flag = 1n << BigInt(bit)
  return (on ? BigInt(mask) | flag : BigInt(mask) & ~flag).toString()
}
export function overrideValue(value: Override, bit: number) {
  return has(value.allow, bit) ? 'allow' : has(value.deny, bit) ? 'deny' : 'inherit'
}
export function setOverride(value: Override, bit: number, mode: string): Override {
  return {
    ...value,
    allow: toggle(value.allow, bit, mode === 'allow'),
    deny: toggle(value.deny, bit, mode === 'deny'),
  }
}

// Keep in sync with ss_core::Permissions::MODERATOR.
export const modMask = [4, 5, 7, 8, 23].reduce((mask, bit) => toggle(mask, bit, true), '0')
export function roleDescription(mask: string) {
  if (has(mask, 0)) return 'Full server access, including private channels.'
  if (mask === modMask) return 'Moderate messages and voice. Can kick members.'
  if (mask === '5631488') return 'Chat, upload, react, join voice, share screens and invite.'
  return (
    permissions
      .filter((_, bit) => has(mask, bit))
      .map(([name]) => name)
      .join(', ') || 'No additional permissions.'
  )
}

export function memberName(name: string) {
  return name.replace(/ \(@[^)]+\)$/, '')
}

// Profile changes don't refresh the snapshot, so take names from the live view.
export function withCurrentNames(data: RoleSnapshot, members: MemberView[]): RoleSnapshot {
  const names = new Map(
    members.map((m) => [
      m.id,
      m.displayName ? m.displayName + ' (@' + m.username + ')' : m.username,
    ]),
  )
  return { ...data, members: data.members.map((m) => ({ ...m, name: names.get(m.id) ?? m.name })) }
}

export const channelName = (channel: { kind: number; name: string }) =>
  (channel.kind === 2 ? '#' : '') + channel.name
export const channelType = (channel: { kind: number; inviteOnly?: boolean }) =>
  channel.inviteOnly
    ? 'Invite only'
    : channel.kind === 2
      ? 'Text channel'
      : channel.kind === 3
        ? 'Voice channel'
        : 'Category'

export function roleCount(count: number) {
  return !count ? 'Unassigned' : count === 1 ? '1 member' : count + ' members'
}

export function heldPermissions(data: RoleSnapshot, own: string) {
  const ids = data.members.find((member) => member.id === own)?.roleIds ?? []
  return data.roles.reduce(
    (mask, r) => (r.isDefault || ids.includes(r.id) ? mask | BigInt(r.permissions) : mask),
    0n,
  )
}

export type Outcome = 'saved' | 'unsaved' | 'changed'
/** What became of a change whose answer was lost, judged only by the roles the
 * server has now. */
export function roleOutcome(
  action: RoleAction,
  before: RoleSnapshot,
  after: RoleSnapshot,
  overrides: Override[] = [],
): Outcome {
  const judge = (saved: boolean, untouched: boolean): Outcome =>
    saved ? 'saved' : untouched ? 'unsaved' : 'changed'
  const sameFields = (a: RoleFields, b: RoleFields) =>
    a.name === b.name && a.color === b.color && a.permissions === b.permissions
  const sameIds = (a: string[], b: string[]) =>
    a.length === b.length && a.every((id) => b.includes(id))
  const ids = (data: RoleSnapshot) => data.roles.map((r) => r.id)
  switch (action.kind) {
    case 'create':
      return judge(
        after.roles.some((r) => !ids(before).includes(r.id) && sameFields(r, action.fields)),
        true,
      )
    case 'edit': {
      const role = after.roles.find((r) => r.id === action.role)
      if (!role) return 'changed'
      return judge(sameFields(role, action.fields), sameFields(role, action.expected))
    }
    case 'delete':
      return judge(!ids(after).includes(action.role), true)
    case 'move': {
      const wanted = ids(before).filter((id) => id !== action.role)
      const place = action.before === null ? wanted.length : wanted.indexOf(action.before)
      wanted.splice(place, 0, action.role)
      // Someone may have added or deleted other roles meanwhile.
      const shared = (list: string[], other: RoleSnapshot) =>
        list.filter((id) => ids(other).includes(id)).join()
      const now = shared(ids(after), before)
      const untouched = shared(ids(before), after) === now
      return judge(!untouched && shared(wanted, after) === now, untouched)
    }
    case 'assign': {
      const member = after.members.find((m) => m.id === action.member)
      if (!member) return 'changed'
      return judge(sameIds(member.roleIds, action.roles), sameIds(member.roleIds, action.expected))
    }
    case 'override': {
      const row = overrides.find((r) => r.roleId === action.role) ?? { allow: '0', deny: '0' }
      const matches = (value: { allow: string; deny: string }) =>
        row.allow === value.allow && row.deny === value.deny
      return judge(matches(action), matches(action.expected))
    }
  }
}

export type Editor = {
  data: RoleSnapshot
  /** Identifies the read behind `data`. Requests that depend on it are keyed
   * to this, because `data` also follows members' names. */
  snapshot: RoleSnapshot
  busy: boolean
  /** Offline, or not read again since. Text stays readable, nothing changes. */
  paused: boolean
  online: boolean
  /** The open item changed on the server and has to be reloaded first. */
  held: boolean
  dirty: boolean
  /** Null unless the last change failed; its reason, when there is one. */
  failed: string | null
  /** The last change got no answer, and its result isn't known yet. */
  lost: string
  conflict: boolean
  notice: string
  save: (action: RoleAction, message?: string) => Promise<void>
  updateDirty: (dirty: boolean) => void
  /** What the open item needs before it can be saved. */
  report: (needs: { reload: boolean; reading: boolean }) => void
  close: () => void
  reset: () => void
  reload: () => void
}
