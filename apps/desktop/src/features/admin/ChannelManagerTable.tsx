import { GripVertical } from 'lucide-react'
import type { DragEvent } from 'react'
import type { AdminChannel } from '../../lib/generated/AdminChannel'
import { channelKind } from './channels'
import { channelDrop, type ChannelDrop } from './channelDrop'

export type ChannelDrag = { source: AdminChannel; drop: ChannelDrop | null }
export type ChannelChoice = { kind: 'edit' | 'move' | 'delete'; channel: AdminChannel }

type Props = {
  channels: AdminChannel[]
  disabled: boolean
  drag: ChannelDrag | null
  setDrag: (drag: ChannelDrag | null) => void
  choose: (mode: ChannelChoice) => void
  move: (action: ChannelDrop['action']) => void
}

export function ChannelManagerTable({ channels, disabled, drag, setDrag, choose, move }: Props) {
  const names = new Map(channels.map((c) => [c.id, c.name]))
  const destination = (event: DragEvent<HTMLTableRowElement>, target: AdminChannel) => {
    if (!drag || disabled) return null
    const { top, height } = event.currentTarget.getBoundingClientRect()
    const fraction = height ? (event.clientY - top) / height : 0.5
    return channelDrop(channels, drag.source, target, fraction)
  }
  return (
    <div className="channel-table" data-dragging={!!drag}>
      <table>
        <thead>
          <tr>
            <th>Channel</th>
            <th>Type</th>
            <th>Position</th>
            <th>Actions</th>
          </tr>
        </thead>
        <tbody
          onDragLeave={(event) => {
            if (!drag?.drop) return
            // Entering a different cell fires dragleave on the old one,
            // sometimes with no relatedTarget. Keep the new row's preview.
            const { left, right, top, bottom } = event.currentTarget.getBoundingClientRect()
            if (
              event.clientX < left ||
              event.clientX >= right ||
              event.clientY < top ||
              event.clientY >= bottom
            )
              setDrag({ source: drag.source, drop: null })
          }}
        >
          {channels.map((channel) => {
            const moving =
              drag && (drag.source.id === channel.id || drag.source.id === channel.parentId)
            const marker = drag?.drop?.marker === channel.id ? drag.drop : null
            const preview = (event: DragEvent<HTMLTableRowElement>) => {
              if (!drag) return
              const drop = destination(event, channel)
              if (drop) {
                event.preventDefault()
                event.dataTransfer.dropEffect = 'move'
              }
              if (drag.drop?.target !== drop?.target || drag.drop?.edge !== drop?.edge)
                setDrag({ source: drag.source, drop })
            }
            return (
              <tr
                key={channel.id}
                data-child={!!channel.parentId}
                data-moving={!!moving}
                data-drop={marker?.edge}
                data-indent={!!marker?.action.parentId}
                onDragEnter={preview}
                onDragOver={preview}
                onDrop={(event) => {
                  if (!drag) return
                  event.preventDefault()
                  const drop = destination(event, channel)
                  setDrag(null)
                  if (drop) move(drop.action)
                }}
              >
                <td>
                  <div className="channel-identity">
                    <span
                      className="channel-grip"
                      aria-hidden="true"
                      title={`Drag ${channel.name}`}
                      draggable={!disabled}
                      onDragStart={(event) => {
                        if (disabled) return event.preventDefault()
                        event.dataTransfer.effectAllowed = 'move'
                        event.dataTransfer.setData('application/x-sideband-channel', 'move')
                        setDrag({ source: channel, drop: null })
                      }}
                      onDragEnd={() => setDrag(null)}
                    >
                      <GripVertical size={18} />
                    </span>
                    <div>
                      <span>{channel.name}</span>
                      <small>
                        {channel.parentId
                          ? (names.get(channel.parentId) ?? 'Unavailable category')
                          : 'Root'}
                      </small>
                    </div>
                  </div>
                </td>
                <td>{channelKind(channel.kind)}</td>
                <td>{channel.position + 1}</td>
                <td>
                  <div className="channel-tools">
                    {(['edit', 'move', 'delete'] as const).map((kind) => (
                      <button
                        key={kind}
                        className="button secondary"
                        disabled={disabled || !!drag}
                        onClick={() => choose({ kind, channel })}
                      >
                        {kind[0]!.toUpperCase() + kind.slice(1)}
                      </button>
                    ))}
                  </div>
                </td>
              </tr>
            )
          })}
        </tbody>
      </table>
    </div>
  )
}
