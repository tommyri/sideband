// The people an app names (#244). Sideband adds who they are. The app never hears.
import { useMemo } from 'react'
import { useVoiceStore } from '../voice/store'

export interface PersonHere {
  title: string
  name: string
  you: boolean
  talks: boolean
  /** Not in someone who left the server. */
  member?: { avatar: string | null }
}

interface Named {
  key: string
  user: string
  /** What the app calls someone Sideband doesn't know. */
  known: string
}

/** `people` must stay the same list until it changes. */
export function usePeople(server: string, people: Named[]) {
  const members = useVoiceStore((s) => s.views[server]?.members)
  const participants = useVoiceStore((s) => s.views[server]?.participants)
  const own = useVoiceStore((s) => s.views[server]?.ownUserId)
  const speaking = useVoiceStore((s) => s.speaking[server])
  // Apart from who is talking, which changes much more often.
  const known = useMemo(() => {
    const wanted = new Set(people.map(({ user }) => user))
    return new Map(members?.filter(({ id }) => wanted.has(id)).map((member) => [member.id, member]))
  }, [people, members])
  return useMemo(
    () =>
      new Map<string, PersonHere>(
        people.map(({ key, user, known: called }) => {
          const member = known.get(user)
          const talks =
            !!speaking?.includes(user) &&
            !participants?.some(
              (seat) => seat.userId === user && (seat.muted || seat.deafened || seat.serverMuted),
            )
          const name = member?.displayName || member?.username || called || 'Someone'
          const you = user === own
          return [
            key,
            {
              title: you ? 'You' : name,
              name,
              you,
              talks,
              ...(member && !member.deleted && { member: { avatar: member.avatarId ?? null } }),
            },
          ]
        }),
      ),
    [people, known, participants, own, speaking],
  )
}
