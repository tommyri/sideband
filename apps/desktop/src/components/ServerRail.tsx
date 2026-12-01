import { TestingPanel } from '../features/testing/TestingPanel'
import { UpdateControl } from '../features/updates/UpdateControl'
import { isTauri } from '../lib/tauri'
import { QuickProfile } from '../features/profile/QuickProfile'
import { openSettings } from '../features/settings/navigation'
import { Bell, Bug, Plus } from 'lucide-react'
import { useState } from 'react'
import { useAppStore } from '../store/app-store'
import { ActionMenu } from './ActionMenu'
import { RenameServerDialog } from '../features/onboarding/RenameServerDialog'
import { DefaultProfileDialog } from '../features/onboarding/ServerProfiles'
import { serverName } from '../lib/serverName'

import { initials } from '../lib/initials'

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
  return (
    <nav className="server-rail" aria-label="Servers">
      <div className="brand-mark" aria-label="Sideband">
        <img src="/brand/sideband-mark.svg" width={32} height={32} alt="" />
      </div>
      <div className="rail-rule" />
      <div className="server-buttons">
        {servers.map((server) => (
          <ActionMenu
            key={server.id}
            className={`server-button ${selected === server.id ? 'active' : ''}`}
            onActivate={() => select(server.id)}
            label={serverName(server)}
            title={`${serverName(server)} · ${server.status.kind}`}
            actions={[
              { label: 'Rename…', onSelect: () => setRenaming(server.id) },
              { label: 'Default profile…', onSelect: () => setChoosing(server.id) },
            ]}
          >
            {initials(serverName(server))}
            <span className={`status-dot ${server.status.kind}`} />
            {server.unread > 0 && (
              <span className="rail-unread" aria-label={`${server.unread} unread channels`}>
                {server.unread}
              </span>
            )}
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
      <div className="rail-tools" role="group" aria-label="App tools">
        <button
          className="server-button"
          aria-label="Notification settings"
          onClick={(event) => {
            event.currentTarget.focus()
            openSettings('notifications')
          }}
        >
          <Bell size={20} />
        </button>
        {isTauri() && (
          <>
            <UpdateControl />
            <TestingPanel />
          </>
        )}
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
      </div>
      <QuickProfile />
    </nav>
  )
}
