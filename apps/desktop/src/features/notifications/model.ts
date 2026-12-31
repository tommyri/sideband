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
    ],
  ],
  [
    'Connection',
    [
      ['lost', 'Connection lost'],
      ['restored', 'Connection restored'],
    ],
  ],
] as const

export type Sound = (typeof soundGroups)[number][1][number][0]

export type Level = 'all' | 'mentions' | 'none'
export type Preferences = {
  desktop: boolean
  previews: boolean
  hideRoomPreviews?: boolean
  dnd: boolean
  disabledSounds?: Sound[]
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
