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
import { useOutsideClick } from './lib/outsideClick'
import { isTauri } from './lib/tauri'
import { ServerDirectory } from './features/home/ServerDirectory'
import { ServerHome } from './features/onboarding/ServerHome'
import { openOnLaunch, stopLaunch, useLaunch, watchLaunch } from './features/startup/launch'
import { StartupConnection } from './features/startup/StartupConnection'
import { ChannelWorkspace } from './features/channels/ChannelWorkspace'
import { ShortcutGuard } from './features/settings/shortcuts/ShortcutGuard'
import { DiagnosticsLauncher } from './features/diagnostics/DiagnosticsLauncher'
import { VoiceDock } from './features/voice/VoiceDock'
import { takeReturn, type VoiceReturn } from './features/updates/returnToVoice'
import { UpdateReturn } from './features/updates/UpdateReturn'
import { useVoiceStore } from './features/voice/store'

import { AdminHost } from './features/settings/AdminHost'
import { useSettings } from './features/settings/navigation'
import { ResetBar } from './features/settings/ResetNotice'
import { ReviewScreen } from './features/stats/review/ReviewScreen'
import { StatsScreen } from './features/stats/StatsScreen'
import { StatsNotice } from './features/stats/StatsNotice'
import { SettingsWindow } from './features/settings/SettingsWindow'
import { ToastRegion } from './components/Toast'

export default function App() {
  useOutsideClick()
  const server = useAppStore((state) => state.servers.find((s) => s.id === state.selectedServerId))
  const hasServers = useAppStore((s) => !!s.servers.length)
  const stats = useAppStore((s) => s.statsOpen)
  const review = useAppStore((s) => s.review)
  const settings = useSettings((s) => !!s.route)
  const startup = useLaunch((s) => s.current)
  const [links, setLinks] = useState<AppLink[]>([])
  const [startupError, setStartupError] = useState('')
  const [voiceReturn, setVoiceReturn] = useState<VoiceReturn | null>(null)

  useEffect(() => {
    let live = true
    const stopWatching = isTauri() ? watchLaunch() : undefined
    const stopVoice = useVoiceStore.subscribe(({ active }, previous) => {
      if (active && !previous.active) setVoiceReturn(null)
    })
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
            if (!live) return
            openOnLaunch()
            void takeReturn().then((target) => {
              if (live && target && !useVoiceStore.getState().active) setVoiceReturn(target)
            })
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
      stopVoice()
      void listener?.then((stop) => stop?.())
    }
  }, [])

  return (
    <div className="app-shell">
      <div className="top-bars">
        {voiceReturn && !links.length && (
          <UpdateReturn target={voiceReturn} dismiss={() => setVoiceReturn(null)} />
        )}
        {isTauri() && <ResetBar />}
        {isTauri() && <StatsNotice />}
      </div>
      <div className="app-workspace">
        <ServerRail />
        {!server && (isTauri() || hasServers) ? (
          review ? (
            <ReviewScreen open={review} />
          ) : stats ? (
            <StatsScreen />
          ) : (
            <ServerDirectory />
          )
        ) : isTauri() ? (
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
      <AdminHost />
      {/* One for the window, so a toast still shows after its conversation closes. */}
      {!settings && <ToastRegion />}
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
