import type { ChannelView } from '../../lib/generated/ChannelView'

/** What the unread markers of a channel, or a group of channels, say. */
export function unreadText(unread: boolean, mentions: number) {
  const parts = unread ? ['Unread messages'] : []
  if (mentions) parts.push(`${mentions} ${mentions === 1 ? 'mention' : 'mentions'}`)
  return parts.join(', ')
}

/** The channels as they are marked: a muted one shows only its mentions. */
export function marked(channels: ChannelView[], muted: (channel: string) => boolean) {
  return channels.map((channel) =>
    channel.unread && muted(channel.id) ? { ...channel, unread: false } : channel,
  )
}

/** The unread state of every channel in a category. */
export function unreadIn(channels: ChannelView[], category: string) {
  const inside = channels.filter((channel) => channel.parentId === category)
  return {
    unread: inside.some((channel) => channel.unread),
    mentions: inside.reduce((sum, channel) => sum + channel.mentions, 0),
  }
}
