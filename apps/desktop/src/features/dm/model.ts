import type { DmView } from '../../lib/generated/DmView'
import type { MemberView } from '../../lib/generated/MemberView'

/** The user's conversation with themselves: a direct message only they are in. */
export function isOwnDm(dm: DmView, own: string) {
  return dm.kind === 4 && dm.memberIds.length === 1 && dm.memberIds[0] === own
}
/** Who a direct message is with. Yourself in your own; nobody for a group. */
export function dmPartner(dm: DmView, own: string) {
  if (dm.kind !== 4) return undefined
  return isOwnDm(dm, own) ? own : dm.memberIds.find((id) => id !== own)
}
export function dmName(dm: DmView, members: Map<string, MemberView>, own: string) {
  if (dm.kind === 5 && dm.name.trim()) return dm.name
  if (isOwnDm(dm, own)) {
    const me = members.get(own)
    return `${me?.displayName || me?.username || 'Your messages'} (you)`
  }
  return (
    dm.memberIds
      .filter((id) => id !== own)
      .map(
        (id) =>
          members.get(id)?.displayName ||
          members.get(id)?.username ||
          `Former member (${id.slice(-6)})`,
      )
      .join(', ') || 'Group conversation'
  )
}
/** The bot at the other end of a direct message, if there is one. */
export function dmBot(dm: DmView, members: Map<string, MemberView>, own: string) {
  const member = members.get(dmPartner(dm, own) ?? '')
  return member?.bot ? member : undefined
}
export function sortedDms(dms: DmView[]) {
  return [...dms].sort((a, b) => b.lastActivity - a.lastActivity || b.id.localeCompare(a.id))
}
export function dmOnline(dm: DmView, members: Map<string, MemberView>, own: string) {
  return dm.memberIds.some(
    (id) =>
      (id !== own || isOwnDm(dm, own)) &&
      ['online', 'idle', 'do not disturb'].includes(members.get(id)?.presence ?? ''),
  )
}
export function canAddMembers(dm: DmView, own: string) {
  return (
    dm.kind === 5 && dm.creatorId === own && dm.memberIds.includes(own) && dm.memberIds.length < 10
  )
}
/** Badge text for an unread count: the number, or "99+" above 99. */
export function unreadBadge(count: number) {
  return count > 99 ? '99+' : String(count)
}
/** Accessible name for an unread count, with the exact number. */
export function unreadLabel(count: number) {
  return `${count} unread ${count === 1 ? 'message' : 'messages'}`
}

// Never display a partial total as an exact number. Unknown counts use a dot.
export function inboxUnread(dms: DmView[], older = 0): number | null {
  let total = older
  for (const dm of dms) {
    if (dm.unreadCount === null && dm.unread) return null
    total += dm.unreadCount ?? 0
  }
  return total
}

export function dmDetail(dm: DmView, members: Map<string, MemberView>, own: string) {
  if (dm.kind === 5) return dm.memberIds.length + ' people'
  const other = members.get(dmPartner(dm, own) ?? '')
  return other && !other.deleted ? '@' + other.username : 'Former member'
}

export function matchesDm(
  dm: DmView,
  members: Map<string, MemberView>,
  own: string,
  query: string,
) {
  if (!query || dm.name.toLowerCase().includes(query)) return true
  if (isOwnDm(dm, own) && dmName(dm, members, own).toLowerCase().includes(query)) return true
  return dm.memberIds.some((id) => {
    // You are in every conversation, so your own name only finds your own.
    if (id === own && !isOwnDm(dm, own)) return false
    const member = members.get(id)
    return (
      member &&
      !member.deleted &&
      (member.displayName.toLowerCase().includes(query) ||
        ('@' + member.username.toLowerCase()).includes(query))
    )
  })
}
