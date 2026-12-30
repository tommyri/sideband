// The people an app names (#244). Sideband adds who they are. The app never hears.
import { createContext, useContext, useMemo } from 'react'
import type { MemberView } from '../../lib/generated/MemberView'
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

/** Who is here while someone tries an app that isn't installed. */
export const PretendMembers = createContext<{
  me: string
  members: Pick<MemberView, 'id' | 'displayName' | 'username' | 'avatarId' | 'deleted'>[]
} | null>(null)

/** `people` must stay the same list until it changes. */
export function usePeople(server: string, people: Named[]) {
  const pretend = useContext(PretendMembers)
  const here = useVoiceStore((s) => s.views[server]?.members)
  const members = pretend?.members ?? here
  const participants = useVoiceStore((s) => s.views[server]?.participants)
  const ownHere = useVoiceStore((s) => s.views[server]?.ownUserId)
  const own = pretend?.me ?? ownHere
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

/** Everyone who is here, for a field that asks for someone. */
export function useEveryone(server: string) {
  const pretend = useContext(PretendMembers)
  const here = useVoiceStore((s) => s.views[server]?.members)
  const members = pretend?.members ?? here
  return useMemo(
    () =>
      (members ?? [])
        .filter(({ deleted }) => !deleted)
        .map(({ id, displayName, username }) => ({ id, name: displayName || username }))
        .sort((a, b) => a.name.localeCompare(b.name)),
    [members],
  )
}
