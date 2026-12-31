import { Gamepad2 } from 'lucide-react'
import type { MemberView } from '../../lib/generated/MemberView'
import './activity.css'

/** One line: a game with its icon, or the member's own words. */
export function ActivityLine({ member }: { member: Pick<MemberView, 'activity' | 'gameSince'> }) {
  if (member.gameSince === undefined)
    return (
      <span className="activity-line" title={member.activity}>
        <span>{member.activity}</span>
      </span>
    )
  return (
    <span className="activity-line playing" title={`Playing ${member.activity}`}>
      <Gamepad2 size={15} aria-hidden="true" />
      <span>
        <span className="sr-only">Playing </span>
        {member.activity}
      </span>
    </span>
  )
}
