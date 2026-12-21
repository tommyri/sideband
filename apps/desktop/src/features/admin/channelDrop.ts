import type { AdminChannel } from '../../lib/generated/AdminChannel'
import type { ChannelAdminAction } from '../../lib/generated/ChannelAdminAction'

type OrderedChannel = Pick<AdminChannel, 'id' | 'kind' | 'name' | 'parentId' | 'position'>

export type ChannelDrop = {
  edge: 'before' | 'after' | 'into'
  target: OrderedChannel
  marker: string
  action: Extract<ChannelAdminAction, { kind: 'move' }>
}

// The admin snapshot is already in tree order. Positions, unlike row indices,
// count hidden siblings and are relative to each channel's own parent.
export function channelDrop(
  channels: OrderedChannel[],
  source: OrderedChannel,
  target: OrderedChannel,
  fraction: number,
): ChannelDrop | null {
  if (source.id === target.id || source.id === target.parentId) return null
  if (target.parentId && (source.kind === 1 || !channels.some((c) => c.id === target.parentId)))
    return null

  const into = target.kind === 1 && source.kind !== 1 && fraction >= 0.25 && fraction <= 0.75
  const edge = into ? 'into' : fraction < 0.5 ? 'before' : 'after'
  const parentId = into ? target.id : target.parentId
  let position = into ? 0 : target.position + Number(edge === 'after')
  if (source.parentId === parentId) {
    // Don't move past hidden siblings if the visible order wouldn't change.
    const low = Math.min(source.position, position)
    const high = Math.max(source.position, position)
    if (
      !channels.some(
        (c) =>
          c.id !== source.id && c.parentId === parentId && c.position >= low && c.position < high,
      )
    )
      return null
    // The server removes the source before inserting at the requested index.
    if (source.position < position) position--
  }

  // An insertion after a category goes below all of its visible children.
  let marker = target.id
  if (edge === 'after' && target.kind === 1) {
    for (const child of channels) if (child.parentId === target.id) marker = child.id
  }
  return {
    target,
    edge,
    marker,
    action: { kind: 'move', channel: source.id, parentId, position },
  }
}
