import { useEffect, useState, type DragEvent } from 'react'
import type { ServerView } from '../../lib/generated/ServerView'
import type { ChannelView } from '../../lib/generated/ChannelView'
import { channelAction } from '../admin/channels'
import { channelDrop, type ChannelDrop } from '../admin/channelDrop'
import { refreshVoice, useVoiceStore } from '../voice/store'
import { errorText } from '../../lib/errors'

type Drag = {
  source: ChannelView
  order: ChannelView[]
  user: string
  drop: ChannelDrop | null
}

// Unread, occupancy and presence updates are harmless during a move.
function sameOrder(previous: ChannelView[], current: ChannelView[]) {
  return (
    previous.length === current.length &&
    previous.every((a, index) => {
      const b = current[index]!
      return a.id === b.id && a.parentId === b.parentId && a.position === b.position
    })
  )
}

export function useChannelDrag(
  server: string,
  view: ServerView | undefined,
  connected: boolean,
  collapsed: Set<string>,
) {
  const enabled = connected && !!view?.canManageChannels
  const channels = view?.channels ?? []
  const [drag, setDrag] = useState<Drag | null>(null)
  const [moving, setMoving] = useState(false)
  const [notice, setNotice] = useState<{ name: string; reason: string; user: string } | null>(null)
  if (drag && drag.user !== view?.ownUserId) setDrag(null)
  else if (drag && (!enabled || !sameOrder(drag.order, channels))) {
    setDrag(null)
    setNotice({
      name: drag.source.name,
      user: drag.user,
      reason: enabled
        ? 'Channels changed. Try moving it again.'
        : 'You no longer have permission to manage channels.',
    })
  }
  const dragging = !!drag
  useEffect(() => {
    if (!dragging) return
    const cancel = () => setDrag(null)
    const escape = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        e.stopPropagation()
        cancel()
      }
    }
    window.addEventListener('dragend', cancel)
    window.addEventListener('drop', cancel)
    window.addEventListener('keydown', escape, true)
    return () => {
      window.removeEventListener('dragend', cancel)
      window.removeEventListener('drop', cancel)
      window.removeEventListener('keydown', escape, true)
    }
  }, [dragging])

  async function move({ source, user, order }: Drag, drop: ChannelDrop) {
    // A subscribed update can precede the DOM commit for the drop.
    const latest = useVoiceStore.getState().views[server]
    if (
      !latest?.canManageChannels ||
      latest.ownUserId !== user ||
      !sameOrder(order, latest.channels)
    )
      return
    setMoving(true)
    try {
      await channelAction(server, drop.action)
    } catch (error) {
      setNotice({ user, name: source.name, reason: errorText(error) })
    } finally {
      // Never reorder speculatively. The server includes hidden siblings.
      await refreshVoice(server)
      setMoving(false)
    }
  }

  function source(channel: ChannelView) {
    return {
      draggable: enabled && !moving,
      onDragStart(event: DragEvent) {
        if (!enabled || !view || moving) return event.preventDefault()
        event.dataTransfer.effectAllowed = 'move'
        event.dataTransfer.setData('application/x-sideband-channel', 'move')
        setNotice(null)
        setDrag({ user: view.ownUserId, source: channel, order: channels, drop: null })
      },
    }
  }
  function target(channel: ChannelView) {
    if (!drag) return {}
    const destination = (event: DragEvent) => {
      const { top, height } = event.currentTarget.getBoundingClientRect()
      const fraction = height ? (event.clientY - top) / height : 0.5
      return channelDrop(channels, drag.source, channel, fraction)
    }
    const preview = (event: DragEvent) => {
      const drop = destination(event)
      if (drop) event.preventDefault()
      event.dataTransfer.dropEffect = drop ? 'move' : 'none'
      if (drag.drop?.target.id !== drop?.target.id || drag.drop?.edge !== drop?.edge)
        setDrag({ ...drag, drop })
    }
    return {
      onDragEnter: preview,
      onDragOver: preview,
      onDrop(event: DragEvent) {
        event.preventDefault()
        const drop = destination(event)
        setDrag(null)
        if (drop) void move(drag, drop)
      },
    }
  }
  function marker(channel: ChannelView) {
    const drop = drag?.drop
    if (!drop) return
    const id = collapsed.has(drop.target.id) ? drop.target.id : drop.marker
    return id === channel.id ? drop.edge : undefined
  }
  function scroll(event: DragEvent<HTMLElement>) {
    if (!drag) return
    const el = event.currentTarget
    const { top, bottom } = el.getBoundingClientRect()
    if (event.clientY < top + 32) el.scrollTop -= 20
    else if (event.clientY > bottom - 32) el.scrollTop += 20
    if (drag.drop && !(event.target as Element).closest('.room-channel-row,.channel-category-row'))
      setDrag({ ...drag, drop: null })
  }
  return {
    source,
    target,
    marker,
    scroll,
    movingId: drag?.source.id,
    notice: notice?.user === view?.ownUserId ? notice : null,
    dismiss: () => setNotice(null),
  }
}
