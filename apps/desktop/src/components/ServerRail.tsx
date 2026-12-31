import { Bug, Plus } from 'lucide-react'
import { useState } from 'react'
import { useAppStore } from '../store/app-store'
import { ActionMenu } from './ActionMenu'
import { RenameServerDialog } from '../features/onboarding/RenameServerDialog'
import { DefaultProfileDialog } from '../features/onboarding/ServerProfiles'
import { serverName } from '../lib/serverName'
import { stopLaunch } from '../features/startup/launch'
import { ServerMark } from './ServerIdentity'
import { unreadBadge } from '../features/dm/model'
import type { ServerSummary } from '../lib/generated/ServerSummary'

function railText(server: ServerSummary) {
  if (!server.unread) return server.otherUnread ? 'Unread messages' : ''
  return `${server.unread} ${server.unread === 1 ? 'message' : 'messages'} for you`
}

export function ServerRail() {
  const servers = useAppStore((state) => state.servers)
  const selected = useAppStore((state) => state.selectedServerId)
  const select = useAppStore((state) => state.selectServer)
  const openConnect = useAppStore((state) => state.setConnectOpen)
  const toggleDebug = useAppStore((state) => state.toggleDebug)
  const [renaming, setRenaming] = useState<string | null>(null)
  const [choosing, setChoosing] = useState<string | null>(null)
  const renamed = servers.find((s) => s.id === renaming)
  const chosen = servers.find((s) => s.id === choosing)
  const home = !selected
  const mark = <img src="/brand/sideband-mark.svg" width={32} height={32} alt="" />
  return (
    <nav className="server-rail" aria-label="Servers">
      <button
        className="brand-mark icon-button"
        aria-label="Sideband"
        aria-current={home ? 'page' : undefined}
        title="Home"
        onClick={() => {
          stopLaunch()
          select(null)
        }}
      >
        {mark}
      </button>
      <div className="rail-rule" />
      <div className="server-buttons">
        {servers.map((server) => (
          <ActionMenu
            key={server.id}
            className={`server-button ${selected === server.id ? 'active' : ''}`}
            onActivate={() => select(server.id)}
            label={serverName(server)}
            title={`${serverName(server)} · ${server.status.kind}`}
            triggerProps={{ 'aria-describedby': 'server-state-' + server.id }}
            actions={[
              { label: 'Rename…', onSelect: () => setRenaming(server.id) },
              { label: 'Default profile…', onSelect: () => setChoosing(server.id) },
            ]}
          >
            <ServerMark
              key={server.appearance?.revision}
              name={serverName(server)}
              target={server}
              hasPublicIcon={
                server.status.kind === 'connected' && !!server.appearance?.hasPublicIcon
              }
            />
            <span className={`status-dot ${server.status.kind}`} />
            {server.unread > 0 ? (
              <span className="rail-unread" aria-hidden="true">
                {unreadBadge(server.unread)}
              </span>
            ) : (
              server.otherUnread && <span className="unread-marker" aria-hidden="true" />
            )}
            <span id={'server-state-' + server.id} hidden>
              {[server.status.kind, railText(server)].filter(Boolean).join(', ')}
            </span>
          </ActionMenu>
        ))}
        {renamed && <RenameServerDialog server={renamed} close={() => setRenaming(null)} />}
        {chosen && <DefaultProfileDialog server={chosen} close={() => setChoosing(null)} />}
        <button
          className="server-button add-server"
          onClick={(event) => {
            event.currentTarget.focus()
            openConnect(true)
          }}
          aria-label="Add server"
        >
          <Plus size={20} />
        </button>
      </div>
      {import.meta.env.DEV && (
        <button
          className="server-button"
          aria-label="Toggle event inspector"
          title="Event inspector (development builds only)"
          onClick={toggleDebug}
        >
          <Bug size={20} />
        </button>
      )}
    </nav>
  )
}
