import { useEffect, useState } from 'react'
import { ChannelSidebar } from './components/ChannelSidebar'
import { listenForAppLinks, type AppLink } from './features/onboarding/app-links'
import { ConnectDialog } from './components/ConnectDialog'
import { Conversation } from './components/Conversation'
import { DebugPanel } from './components/DebugPanel'
import { MemberList } from './components/MemberList'
import { ServerRail } from './components/ServerRail'
import { subscribeToClientEvents } from './lib/events'
import { refreshServers, useAppStore } from './store/app-store'
import { isTauri } from './lib/tauri'
import { ServerHome } from './features/onboarding/ServerHome'
import { openOnLaunch, stopLaunch, useLaunch, watchLaunch } from './features/startup/launch'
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
  const [links, setLinks] = useState<AppLink[]>([])
  const [startupError, setStartupError] = useState('')

  useEffect(() => {
    let live = true
    const stopWatching = isTauri() ? watchLaunch() : undefined
    const listener = isTauri()
      ? listenForAppLinks((link) => {
          if (!live) return
          stopLaunch()
          // Keep the active request and one waiting link. Further launches
          // cannot evict a pairing request or silently replace an invitation.
          setLinks((pending) => {
            if (pending.length >= 2 || (pending.length && link.kind === 'invalid')) return pending
            if (pending.some((item) => item.kind === link.kind && item.value === link.value))
              return pending
            return [...pending, link]
          })
        }).catch(() => undefined)
      : undefined
    void subscribeToClientEvents()
      .then(() => {
        if (live) return refreshServers()
      })
      .then(() => {
        if (live && isTauri())
          return listener?.then(() => {
            if (live) openOnLaunch()
          })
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
      void listener?.then((stop) => stop?.())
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
      <ConnectDialog incoming={links[0]} consume={() => setLinks((items) => items.slice(1))} />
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
