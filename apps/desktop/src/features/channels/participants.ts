import type { ParticipantView } from '../../lib/generated/ParticipantView'
export function seatOrder(own: string) {
  return (a: ParticipantView, b: ParticipantView) =>
    Number(a.userId === own) - Number(b.userId === own) ||
    a.userId.localeCompare(b.userId) ||
    a.connectionId.localeCompare(b.connectionId)
}
const colors = ['sage', 'lilac', 'clay', 'sand'] as const
export function avatarColor(user: string) {
  let hash = 0
  for (const c of user) hash = (31 * hash + c.charCodeAt(0)) | 0
  return colors[(hash ^ (hash >>> 16)) & 3]
}
