import { initials } from '../../lib/initials'

import { avatarColor } from './participants'
// The member projection currently carries names and IDs, but no photo.
export function ParticipantAvatar({ name, user }: { name: string; user: string }) {
  return (
    <span aria-hidden="true" className="participant-avatar" data-color={avatarColor(user)}>
      {initials(name)}
    </span>
  )
}
