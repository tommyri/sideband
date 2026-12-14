import { useEffect, useState } from 'react'
import { ChannelSidebar } from './components/ChannelSidebar'
import { ConnectDialog } from './components/ConnectDialog'
import { Conversation } from './components/Conversation'
import { DebugPanel } from './components/DebugPanel'
import { MemberList } from './components/MemberList'
import { ServerRail } from './components/ServerRail'
import { subscribeToClientEvents } from './lib/events'
import { refreshServers, useAppStore } from './store/app-store'
import { isTauri } from './lib/tauri'
import { ServerHome } from './features/onboarding/ServerHome'
import { getLocalProfile } from './features/onboarding/localProfile'
import { ChannelWorkspace } from './features/channels/ChannelWorkspace'
import { ShortcutGuard } from './features/settings/shortcuts/ShortcutGuard'
import { DiagnosticsPanel } from './features/diagnostics/DiagnosticsPanel'
import { VoiceDock } from './features/voice/VoiceDock'

import { SettingsWindow } from './features/settings/SettingsWindow'
import { ToastRegion } from './components/Toast'

export default function App() {
  const theme = useAppStore((state) => state.theme)
  const server = useAppStore((state) => state.servers.find((s) => s.id === state.selectedServerId))
  const [startupError, setStartupError] = useState('')

  useEffect(() => {
    let live = true
    let stopWatching: (() => void) | undefined
    void subscribeToClientEvents()
      .then(() => {
        if (live) return refreshServers()
      })
      .then(() => {
        if (!live || !isTauri()) return
        const app = useAppStore.getState()
        if (app.connectOpen) return
        if (!app.servers.length) app.setConnectOpen(true)
        // Everything in Sideband belongs to a profile, so the first one comes before the app.
        else {
          // An explicit join or server switch supersedes startup, even if the dialog
          // has already closed by the time the credential store replies.
          let current = true
          stopWatching = useAppStore.subscribe((state) => {
            if (state.connectOpen || state.selectedServerId !== app.selectedServerId)
              current = false
          })
          void getLocalProfile()
            .then((name) => {
              if (live && current && name === null) app.setConnectOpen(true)
            })
            .catch(() => {
              // An unreadable profile is reported where it is needed.
            })
            .finally(stopWatching)
        }
      })
      .catch(() => {
        if (live)
          setStartupError(
            'Could not load saved servers. Restart the app and check that its data directory is writable.',
          )
      })
    return () => {
      live = false
      stopWatching?.()
    }
  }, [])

  return (
    <div className="app-shell" data-theme={theme}>
      <div className="app-workspace">
        <ServerRail />
        {isTauri() ? (
          server && ['connected', 'reconnecting', 'restoring'].includes(server.status.kind) ? (
            <ChannelWorkspace key={server.id} server={server.id} />
          ) : (
            <ServerHome />
          )
        ) : (
          <>
            <ChannelSidebar />
            <Conversation />
            <MemberList />
          </>
        )}
        {startupError && (
          <p role="alert" className="startup-error">
            {startupError}
          </p>
        )}
        {/* Development builds only: Vite drops the inspector from packaged builds. */}
        {import.meta.env.DEV && <DebugPanel />}
      </div>
      <ConnectDialog />
      <SettingsWindow />
      {/* One for the window, so a toast still shows after its conversation closes. */}
      <ToastRegion />
      {isTauri() && (
        <>
          <ShortcutGuard />
          <DiagnosticsPanel />
          <VoiceDock />
        </>
      )}
    </div>
  )
}
