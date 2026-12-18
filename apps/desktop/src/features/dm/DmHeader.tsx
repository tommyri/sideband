import type { ServerView } from '../../lib/generated/ServerView'
import type { DmView } from '../../lib/generated/DmView'
import { canAddMembers } from './model'
import { MemberRow } from '../channels/MemberRow'
import type { DmMode } from './DmDialog'
export function DmHeader({
  server,
  onMenu,
  conversation,
  view,
  connected,
  canInvite = true,
  manage,
}: {
  server: string
  onMenu: (id: string) => void
  conversation: DmView
  view: ServerView
  connected: boolean
  canInvite?: boolean
  manage: (mode: DmMode) => void
}) {
  const members = new Map(view.members.map((m) => [m.id, m]))
  return (
    <div className="dm-header">
      <section aria-label="Participants">
        <h3>
          {conversation.memberIds.length}{' '}
          {conversation.memberIds.length === 1 ? 'participant' : 'participants'}
        </h3>
        <ul>
          {conversation.memberIds.map((id) => {
            const member = members.get(id)
            return (
              <li key={id}>
                {member && !member.deleted ? (
                  <MemberRow
                    server={server}
                    inChatRoster
                    member={member}
                    participant={view.participants.find((p) => p.userId === id)}
                    onMenu={onMenu}
                  />
                ) : (
                  'Former member'
                )}
              </li>
            )
          })}
        </ul>
      </section>
      {conversation.kind === 5 && (
        <div className="dm-header-actions">
          <button
            className="button secondary"
            disabled={!connected || !canInvite || !canAddMembers(conversation, view.ownUserId)}
            title="Only the creator can add people, up to 10 total."
            onClick={() => manage('add')}
          >
            Add members
          </button>
          <button
            className="button secondary"
            disabled={!connected}
            onClick={() => manage('rename')}
          >
            Rename
          </button>
          <button
            className="button secondary"
            disabled={!connected}
            onClick={() => manage('leave')}
          >
            Leave group
          </button>
        </div>
      )}
    </div>
  )
}
