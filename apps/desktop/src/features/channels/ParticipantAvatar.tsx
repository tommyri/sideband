import { initials } from '../../lib/initials'
import { MemberPhoto } from '../profile/MemberPhoto'
import { avatarColor } from './participants'

export function ParticipantAvatar({
  server,
  name,
  user,
  avatar,
}: {
  server: string
  name: string
  user: string
  avatar?: string | null
}) {
  return (
    <span aria-hidden="true" className="participant-avatar" data-color={avatarColor(user)}>
      <MemberPhoto server={server} user={user} avatar={avatar}>
        {initials(name)}
      </MemberPhoto>
    </span>
  )
}
