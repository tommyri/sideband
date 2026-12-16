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
import { openOnLaunch, useLaunch, watchLaunch } from './features/startup/launch'
import { StartupConnection } from './features/startup/StartupConnection'
import { ChannelWorkspace } from './features/channels/ChannelWorkspace'
import { ShortcutGuard } from './features/settings/shortcuts/ShortcutGuard'
import { DiagnosticsLauncher } from './features/diagnostics/DiagnosticsLauncher'
import { VoiceDock } from './features/voice/VoiceDock'

import { SettingsWindow } from './features/settings/SettingsWindow'
import { ToastRegion } from './components/Toast'

export default function App() {
  const server = useAppStore((state) => state.servers.find((s) => s.id === state.selectedServerId))
  const startup = useLaunch((s) => s.current)
  const [startupError, setStartupError] = useState('')

  useEffect(() => {
    let live = true
    const stopWatching = isTauri() ? watchLaunch() : undefined
    void subscribeToClientEvents()
      .then(() => {
        if (live) return refreshServers()
      })
      .then(() => {
        if (live && isTauri()) openOnLaunch()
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
    <div className="app-shell">
      <div className="app-workspace">
        <ServerRail />
        {isTauri() ? (
          server && startup?.target.serverId === server.id ? (
            <StartupConnection server={server} current={startup} />
          ) : server && ['connected', 'reconnecting', 'restoring'].includes(server.status.kind) ? (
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
          <DiagnosticsLauncher />
          <VoiceDock />
        </>
      )}
    </div>
  )
}
