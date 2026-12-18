import { useMemo } from 'react'
import type { ServerView } from '../../lib/generated/ServerView'
import { MemberRow } from './MemberRow'

export function ChatMembers({
  server,
  view,
  onMenu,
}: {
  server: string
  view: ServerView
  onMenu: (id: string) => void
}) {
  const seats = useMemo(
    () => new Map(view.participants.map((p) => [p.userId, p])),
    [view.participants],
  )
  const groups = useMemo(() => {
    const byRole = new Map<
      string,
      { name: string; position: number; users: ServerView['members'] }
    >()
    for (const member of view.members) {
      // Deleted accounts are retained for old messages only.
      if (member.deleted) continue
      const id = member.rolePosition + ':' + member.roleName
      let group = byRole.get(id)
      if (!group) {
        group = { name: member.roleName, position: member.rolePosition, users: [] }
        byRole.set(id, group)
      }
      group.users.push(member)
    }
    return Array.from(byRole.values()).sort((a, b) => b.position - a.position)
  }, [view.members])
  return (
    <>
      {groups.map((group) => (
        <section key={group.position + ':' + group.name}>
          <h3>
            {group.name} — {group.users.length}
          </h3>
          {group.users.map((member) => (
            <MemberRow
              key={member.id}
              server={server}
              inChatRoster
              member={member}
              participant={seats.get(member.id)}
              onMenu={onMenu}
            />
          ))}
        </section>
      ))}
    </>
  )
}
