// Someone an app names outside a scene, in a list or a table (#244). Sideband
// draws the picture and the name, and pressing them opens their usual profile.
import { useMemo } from 'react'
import { initials } from '../../lib/initials'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import { usePeople } from './people'
import type { PersonPart } from './view'

export function AppPerson({
  server,
  part: { user, known },
  openProfile,
}: {
  server: string
  part: PersonPart
  openProfile: (user: string) => void
}) {
  const person = usePeople(
    server,
    useMemo(() => [{ key: user, user, known }], [user, known]),
  ).get(user)!
  const inside = (
    <>
      {person.member ? (
        <ParticipantAvatar
          server={server}
          user={user}
          name={person.name}
          avatar={person.member.avatar}
        />
      ) : (
        <span className="app-person-left" aria-hidden="true">
          {initials(person.name)}
        </span>
      )}
      <strong dir="auto">{person.title}</strong>
      {person.talks && <span className="sr-only">, talking</span>}
    </>
  )
  if (!person.member) return <span className="app-person">{inside}</span>
  return (
    <button
      type="button"
      className="app-person"
      aria-haspopup="dialog"
      data-talks={person.talks || undefined}
      onClick={() => openProfile(user)}
      onContextMenu={(event) => {
        event.preventDefault()
        openProfile(user)
      }}
    >
      {inside}
    </button>
  )
}
