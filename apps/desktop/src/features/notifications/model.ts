export const soundGroups = [
  [
    'Messages',
    [
      ['directMessage', 'Direct messages'],
      ['mention', 'Mentions'],
      ['channelMessage', 'Channel messages'],
    ],
  ],
  [
    'Voice',
    [
      ['join', 'Joined voice'],
      ['leave', 'Left voice'],
      ['mute', 'Mute'],
      ['unmute', 'Unmute'],
      ['deafen', 'Deafen'],
      ['moved', 'Moved by a moderator'],
    ],
  ],
  [
    'Connection',
    [
      ['lost', 'Connection lost'],
      ['restored', 'Connection restored'],
      ['kicked', 'Kicked from a server'],
      ['banned', 'Banned from a server'],
    ],
  ],
] as const

export type Sound = (typeof soundGroups)[number][1][number][0]

export const soundCount = soundGroups.reduce((n, [, sounds]) => n + sounds.length, 0)

/** An installed pack. Sideband's own sounds, Wood, aren't one. */
export type SoundPack = {
  id: string
  name: string
  author: string
  sounds: Sound[]
  mine?: boolean
}

export type Level = 'all' | 'mentions' | 'none'
export type Preferences = {
  desktop: boolean
  previews: boolean
  hideRoomPreviews?: boolean
  dnd: boolean
  disabledSounds?: Sound[]
  /** The chosen pack. Absent for Wood. */
  soundPack?: string
  mutedServers: string[]
  channels: Record<string, Level>
}
export const defaults: Preferences = {
  desktop: false,
  previews: false,
  dnd: false,
  mutedServers: [],
  channels: {},
}
/** Whether a channel is muted, by itself or with its server. */
export function isMuted(p: Preferences | undefined, server: string, channel: string) {
  return !!p && silencedBy({ ...p, dnd: false }, server, channel) !== null
}
/** Why nothing in a channel alerts, not even a mention. */
export function silencedBy(p: Preferences, server: string, channel: string) {
  if (p.dnd) return 'dnd'
  if (p.mutedServers.includes(server)) return 'server'
  return p.channels[`${server}/${channel}`] === 'none' ? 'channel' : null
}
