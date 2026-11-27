import { WatchStream } from '../stream/StreamControls'
import { memo, useId } from 'react'
import type { MemberView } from '../../lib/generated/MemberView'
import type { ParticipantView } from '../../lib/generated/ParticipantView'
import { useVoiceStore } from '../voice/store'

export const MemberRow = memo(function MemberRow({
  server,
  member,
  participant,
  inChatRoster = false,
  onMenu,
}: {
  server: string
  member: MemberView
  participant?: ParticipantView
  inChatRoster?: boolean
  onMenu: (id: string) => void
}) {
  const speaking = useVoiceStore((s) => s.speaking[server]?.includes(member.id) ?? false)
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
      className="live-member"
      draggable={member.canMove && !!participant}
      onDragStart={(event) => {
        event.dataTransfer.setData(
          'application/x-socialspeak-member',
          JSON.stringify({ server, user: member.id }),
        )
        event.dataTransfer.effectAllowed = 'move'
      }}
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
          {inChatRoster && presence}
        </span>
        <span className="member-names">
          <strong>
            {name}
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
        {!inChatRoster && presence}
      </button>
      {participant && (
        <WatchStream server={server} user={member.id} channel={participant.channelId} />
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
