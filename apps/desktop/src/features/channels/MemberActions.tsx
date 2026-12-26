import { AtSign, MessageSquare, Monitor } from 'lucide-react'
import { useContext, useState, type ReactNode } from 'react'
import { ActionMenu } from '../../components/ActionMenu'
import type { MemberView } from '../../lib/generated/MemberView'
import { openDm } from '../dm/api'
import { openViewer, useStreams } from '../stream/store'
import { showVoiceError, useVoiceStore, voiceReason } from '../voice/store'
import { MemberAccess } from './memberAccess'

export function MemberActions({
  server,
  member,
  className,
  onMenu,
  id,
  children,
}: {
  server: string
  member: MemberView
  className: string
  onMenu: (id: string) => void
  id?: string
  children: ReactNode
}) {
  const access = useContext(MemberAccess)
  const own = useVoiceStore((s) => s.views[server]?.ownUserId === member.id)
  const existing = useVoiceStore(
    (s) =>
      access === 'existing' &&
      s.views[server]?.directMessages.some(
        (dm) => dm.kind === 4 && dm.memberIds.includes(member.id),
      ),
  )
  const channel = useVoiceStore((s) =>
    s.active?.ready && s.active.serverId === server ? s.active.channelId : undefined,
  )
  const track = useStreams((s) =>
    channel
      ? s.views[server]?.tracks.find((t) => t.user === member.id && t.channel === channel)?.track
      : undefined,
  )
  const [busy, setBusy] = useState(false)
  const profile = () => onMenu(member.id)
  const name = member.displayName || member.username
  async function run(action: () => Promise<void>, failed: string) {
    if (busy) return
    setBusy(true)
    try {
      await action()
    } catch (error) {
      showVoiceError(`${failed}. ${voiceReason(error, server)}`)
    } finally {
      setBusy(false)
    }
  }
  // Self has no Message or Watch action. Go straight to their own controls.
  if (own)
    return (
      <button
        type="button"
        id={id}
        className={className}
        aria-haspopup="dialog"
        onClick={(event) => {
          event.currentTarget.focus()
          profile()
        }}
        onContextMenu={(event) => {
          event.preventDefault()
          event.currentTarget.focus()
          profile()
        }}
      >
        {children}
      </button>
    )
  return (
    <ActionMenu
      triggerId={id}
      className={className}
      label={name + ' actions'}
      labelFromContents
      title=""
      menuClassName="member-actions"
      onContextAction={profile}
      actions={[
        {
          label: 'Message ' + name,
          icon: <MessageSquare size={18} aria-hidden="true" />,
          disabled: busy || (access !== 'all' && !existing),
          onSelect: () =>
            void run(
              () => openDm(server, member.id),
              `Couldn’t open a direct message with ${name}`,
            ),
        },
        {
          label: 'Watch screen',
          icon: <Monitor size={18} aria-hidden="true" />,
          disabled: busy || access === 'offline',
          hidden: track === undefined,
          onSelect: () => {
            if (track !== undefined)
              void run(() => openViewer(server, track), `Couldn’t watch ${name}’s screen`)
          },
        },
        { label: 'View profile', icon: <AtSign size={18} aria-hidden="true" />, onSelect: profile },
      ]}
    >
      {children}
    </ActionMenu>
  )
}
