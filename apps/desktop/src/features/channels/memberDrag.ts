import type { ApiError } from '../../lib/generated/ApiError'
import type { ChannelView } from '../../lib/generated/ChannelView'
import type { MemberView } from '../../lib/generated/MemberView'
import type { ParticipantView } from '../../lib/generated/ParticipantView'
import { joinVoice, memberAction } from '../voice/api'
import { runVoice } from '../voice/store'

/** The drag type a member row carries; only Sideband reads it. */
export const MEMBER_DRAG_TYPE = 'application/x-socialspeak-member'

/** A member row being dragged in one server's channel list. */
export type MemberDrag = {
  server: string
  user: string
  name: string
  /** Your own row: dropping it joins the room instead of moving you. */
  self: boolean
  /** The room the member is in now. */
  from: string
}

/**
 * Whether a row in the channel list can be dragged: the member must be in a
 * voice room, and you must either be allowed to move them (Move members and a
 * role at their level or above) or be dragging your own seat from this app.
 */
export function memberDrag(
  server: string,
  member: MemberView,
  participant: ParticipantView | undefined,
  ownUserId: string,
  /** The room this app sits in on `server`, if any. */
  seat: string | null,
): MemberDrag | null {
  if (!participant) return null
  const self = member.id === ownUserId
  if (self) {
    // Another device of yours may sit in a room too. Only this app's own seat
    // can be dragged, because the drop joins from here.
    if (seat !== participant.channelId) return null
  } else if (!member.canMove) return null
  return {
    server,
    user: member.id,
    name: member.displayName || member.username,
    self,
    from: participant.channelId,
  }
}

export type DropVerdict = { allowed: true } | { allowed: false; reason: string }

/**
 * Whether `drag` may be dropped on `room`. Only voice rooms take a drop. The
 * server rechecks every move and join; this only rules out what the list
 * already knows.
 */
export function dropVerdict(
  drag: MemberDrag,
  room: ChannelView,
  connected: boolean,
): DropVerdict | null {
  if (room.kind !== 3) return null
  if (!connected) return { allowed: false, reason: 'Reconnect to move members' }
  if (room.id === drag.from)
    return { allowed: false, reason: drag.self ? 'You’re here' : `${drag.name} is here` }
  if (drag.self && !room.canJoin) return { allowed: false, reason: 'You can’t join this room' }
  return { allowed: true }
}

/** Why the server refused to move `name` into `room`, as one sentence. */
export function moveFailure(error: Partial<ApiError> | null, name: string, room: string) {
  const prefix = `Could not move ${name} to ${room}.`
  const message = error?.message ?? ''
  const reasons: Record<string, string> = {
    'missing move members': 'You need the Move members permission.',
    'cannot move a higher role': `${name} has a higher role than yours. You can move members whose highest role is at your level or below.`,
    'cannot move an administrator': 'Only an administrator can move an administrator.',
    // A server from before members at your own level could be moved.
    'cannot act on that member':
      'This server only lets you move members whose highest role is below yours.',
    'not in a voice channel': `${name} is no longer in a voice room.`,
    'missing view channel': `${name} can’t see ${room}.`,
    'unknown channel': `${room} is no longer available.`,
    'not a voice channel': `${room} is not a voice room.`,
  }
  if (error?.code === 'disconnected')
    return `${prefix} The server is disconnected. Reconnect before trying again.`
  return `${prefix} ${reasons[message] ?? (message ? `${message.charAt(0).toUpperCase()}${message.slice(1)}.` : 'Please try again.')}`
}

/** Moves another member into `room`, showing the server's reason if it refuses. */
export function moveMember(
  server: string,
  user: string,
  name: string,
  room: Pick<ChannelView, 'id' | 'name'>,
) {
  return runVoice(
    () =>
      memberAction({
        serverId: server,
        userId: user,
        action: 'move',
        channelId: room.id,
        enabled: null,
        volume: null,
        reason: null,
      }),
    null,
    (failure) => moveFailure(failure, name, room.name),
  )
}

/** Drops `drag` on `room`: your own row joins the room, anyone else is moved. */
export function dropMember(drag: MemberDrag, room: Pick<ChannelView, 'id' | 'name'>) {
  if (drag.self)
    return runVoice(() => joinVoice(drag.server, room.id), {
      serverId: drag.server,
      channelId: room.id,
    })
  return moveMember(drag.server, drag.user, drag.name, room)
}
