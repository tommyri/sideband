import { WatchStream } from '../stream/StreamControls'
import { useStreams } from '../stream/store'
import { memo, useId } from 'react'
import type { MemberView } from '../../lib/generated/MemberView'
import type { ParticipantView } from '../../lib/generated/ParticipantView'
import { useVoiceStore } from '../voice/store'
import { MEMBER_DRAG_TYPE, memberDrag, type MemberDrag } from './memberDrag'

export const MemberRow = memo(function MemberRow({
  server,
  member,
  participant,
  inChatRoster = false,
  onMenu,
  ownUserId,
  onDrag,
  dragging = false,
}: {
  server: string
  member: MemberView
  participant?: ParticipantView
  inChatRoster?: boolean
  onMenu: (id: string) => void
  /** Set in the channel list, where rows can be dragged onto voice rooms. */
  ownUserId?: string
  onDrag?: (drag: MemberDrag | null) => void
  dragging?: boolean
}) {
  const speaking = useVoiceStore((s) => s.speaking[server]?.includes(member.id) ?? false)
  const seat = useVoiceStore((s) => (s.active?.serverId === server ? s.active.channelId : null))
  const share = useStreams(
    (s) =>
      participant &&
      s.views[server]?.tracks.find(
        (t) => t.user === member.id && t.channel === participant.channelId,
      ),
  )
  const drag =
    onDrag && ownUserId !== undefined
      ? memberDrag(server, member, participant, ownUserId, seat)
      : null
  const tooltip = useId()
  const talking =
    speaking && !participant?.muted && !participant?.deafened && !participant?.serverMuted
  const name = member.displayName || member.username
  const showHandle = !inChatRoster || name.toLowerCase() !== member.username.toLowerCase()
  const presence = (
    <span
      className={`member-presence ${member.presence.replaceAll(' ', '-')}`}
      role="img"
      aria-label={member.presence}
      title={member.presence}
    />
  )
  return (
    <div
      className={`live-member${dragging ? ' dragging' : ''}${share ? ' has-share' : ''}`}
      draggable={!!drag}
      onDragStart={(event) => {
        if (!drag) return
        event.dataTransfer.setData(MEMBER_DRAG_TYPE, JSON.stringify({ server, user: member.id }))
        event.dataTransfer.effectAllowed = 'move'
        // The whole row would carry its hover card into the drag image.
        // The image is a raised copy of the row; the class lasts one frame.
        const button = event.currentTarget.querySelector('.live-member-button')
        if (button) {
          const box = button.getBoundingClientRect()
          button.classList.add('drag-image')
          event.dataTransfer.setDragImage(button, event.clientX - box.left, event.clientY - box.top)
          requestAnimationFrame(() => button.classList.remove('drag-image'))
        }
        onDrag?.(drag)
      }}
      onDragEnd={() => onDrag?.(null)}
    >
      <button
        className="live-member-button"
        id={inChatRoster ? `chat-member-${member.id}` : undefined}
        aria-haspopup="dialog"
        aria-describedby={inChatRoster ? undefined : tooltip}
        onClick={(event) => {
          event.currentTarget.focus()
          onMenu(member.id)
        }}
        onContextMenu={(event) => {
          event.preventDefault()
          event.currentTarget.focus()
          onMenu(member.id)
        }}
      >
        <span
          className={`live-avatar ${talking ? 'speaking' : ''}`}
          aria-label={talking ? 'Speaking' : undefined}
        >
          <span aria-hidden="true">
            {inChatRoster ? Array.from(name)[0]?.toUpperCase() : name.slice(0, 2).toUpperCase()}
          </span>
          {(inChatRoster || share) && presence}
        </span>
        <span className="member-names">
          <strong>
            {name}
            {share && <span className="sr-only"> is sharing their screen</span>}
            {member.bot && (
              <span className="member-bot-tag" title="Bot account">
                BOT
              </span>
            )}
          </strong>
          {showHandle && <small>@{member.username}</small>}
        </span>
        <span className="member-flags">
          {participant?.muted && (
            <span title="Microphone muted" aria-label="Microphone muted">
              M
            </span>
          )}
          {participant?.deafened && (
            <span title="Deafened" aria-label="Deafened">
              D
            </span>
          )}
          {participant?.serverMuted && (
            <span title="Server muted" aria-label="Server muted">
              S
            </span>
          )}
          {member.localMuted && (
            <span title="Muted for you" aria-label="Muted for you">
              L
            </span>
          )}
        </span>
        {!inChatRoster && !share && presence}
      </button>
      {share && (
        <WatchStream key={`${server}:${share.track}`} server={server} share={share} name={name} />
      )}
      {!inChatRoster && (
        <span className="member-hover-card" role="tooltip" id={tooltip}>
          <strong>{member.displayName || member.username}</strong> @{member.username}
          <br />
          {member.roleName} · {member.presence}
          {member.activity && (
            <>
              <br />
              {member.activity}
            </>
          )}
        </span>
      )}
    </div>
  )
})
