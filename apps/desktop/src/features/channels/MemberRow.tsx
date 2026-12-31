import { Gamepad2, HeadphoneOff, MicOff, ShieldOff, VolumeX } from 'lucide-react'
import { MemberActions } from './MemberActions'
import { ParticipantAvatar } from './ParticipantAvatar'
import { ParticipantCard } from './ParticipantCard'
import { ActivityLine } from '../activity/ActivityLine'
import { activityText } from '../activity/text'
import { WatchStream } from '../stream/StreamControls'
import { useStreams } from '../stream/store'
import { memo, useId, useState } from 'react'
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
  const seat = useVoiceStore((s) => {
    const own = s.joining ?? s.active
    return own?.serverId === server ? own.channelId : null
  })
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
  const [anchor, setAnchor] = useState<HTMLButtonElement | null>(null)
  const talking =
    speaking && !participant?.muted && !participant?.deafened && !participant?.serverMuted
  const name = member.displayName || member.username
  const presence = (
    <span
      className={`member-presence ${member.presence.replaceAll(' ', '-')}`}
      role="img"
      aria-label={member.presence}
      title={member.presence}
    />
  )
  const contents = (
    <>
      <span
        className={`live-avatar ${talking ? 'speaking' : ''}`}
        aria-label={talking ? 'Speaking' : undefined}
      >
        <ParticipantAvatar
          server={server}
          avatar={member.avatarId ?? null}
          name={name}
          user={member.id}
        />
        {inChatRoster && presence}
      </span>
      <span className="member-names">
        <strong>
          {name}
          {name.toLowerCase() !== member.username.toLowerCase() && (
            <span className="sr-only"> @{member.username}</span>
          )}
          {share && <span className="sr-only"> is sharing their screen</span>}
          {member.bot && (
            <span className="member-bot-tag" title="Bot account">
              BOT
            </span>
          )}
        </strong>
        {inChatRoster && (
          <small>
            {member.activity ? (
              <ActivityLine member={member} />
            ) : participant ? (
              'In voice'
            ) : (
              member.presence
            )}
          </small>
        )}
      </span>
      <span className="member-flags">
        {!inChatRoster && member.gameSince !== undefined && (
          <span
            role="img"
            className="playing"
            title={activityText(member)}
            aria-label={activityText(member)}
          >
            <Gamepad2 size={16} aria-hidden="true" />
          </span>
        )}
        {participant?.muted && (
          <span role="img" title="Microphone muted" aria-label="Microphone muted">
            <MicOff size={16} aria-hidden="true" />
          </span>
        )}
        {participant?.deafened && (
          <span role="img" title="Deafened" aria-label="Deafened">
            <HeadphoneOff size={16} aria-hidden="true" />
          </span>
        )}
        {participant?.serverMuted && (
          <span role="img" title="Server muted" aria-label="Server muted">
            <ShieldOff size={16} aria-hidden="true" />
          </span>
        )}
        {member.localMuted && (
          <span role="img" title="Muted for you" aria-label="Muted for you">
            <VolumeX size={16} aria-hidden="true" />
          </span>
        )}
      </span>
    </>
  )
  return (
    <div
      className={`live-member${dragging ? ' dragging' : ''}${share ? ' has-share' : ''}`}
      draggable={!!drag}
      onDragStart={(event) => {
        if (!drag) return
        setAnchor(null)
        event.dataTransfer.setData(MEMBER_DRAG_TYPE, JSON.stringify({ server, user: member.id }))
        event.dataTransfer.effectAllowed = 'move'
        // Keep Watch out of the drag image. The class lasts one frame.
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
      {inChatRoster ? (
        <MemberActions
          server={server}
          member={member}
          onMenu={onMenu}
          className="live-member-button"
          id={`chat-member-${member.id}`}
        >
          {contents}
        </MemberActions>
      ) : (
        <button
          className="live-member-button"
          aria-haspopup="dialog"
          aria-describedby={anchor ? tooltip : undefined}
          onMouseEnter={(event) => {
            if (!event.currentTarget.closest('[data-dragging]')) setAnchor(event.currentTarget)
          }}
          onMouseLeave={() => setAnchor(null)}
          onFocus={(event) => setAnchor(event.currentTarget)}
          onBlur={() => setAnchor(null)}
          onClick={(event) => {
            event.currentTarget.focus()
            setAnchor(null)
            onMenu(member.id)
          }}
          onContextMenu={(event) => {
            event.preventDefault()
            event.currentTarget.focus()
            setAnchor(null)
            onMenu(member.id)
          }}
        >
          {contents}
        </button>
      )}
      {share && (
        <WatchStream key={`${server}:${share.track}`} server={server} share={share} name={name} />
      )}
      {anchor && !dragging && (
        <ParticipantCard
          server={server}
          id={tooltip}
          member={member}
          anchor={anchor}
          presence={presence}
          dismiss={() => setAnchor(null)}
        />
      )}
    </div>
  )
})
