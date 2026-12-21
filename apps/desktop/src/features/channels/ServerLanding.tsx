import { useVoiceStore } from '../voice/store'
import { useState, type ReactNode } from 'react'
import type { ServerView } from '../../lib/generated/ServerView'
import { welcomePage, hasContent, type Publication } from '../welcome/model'
import { Overview } from '../welcome/Overview'
import { openSettings } from '../settings/navigation'
import welcome from '../../assets/home-welcome.png'
import { WelcomeContent } from '../welcome/WelcomeContent'
import { useSettingsUpdates } from '../admin/useSettingsUpdates'
import { ChevronDown, Headphones, Settings } from 'lucide-react'
import { HeadsetCheck } from '../settings/audio/HeadsetCheck'
import { dismissHeadsetCheck } from '../settings/audio/headsetOffer'
import { ActionMenu } from '../../components/ActionMenu'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import { useAppStore } from '../../store/app-store'
import { serverName } from '../../lib/serverName'

export function ServerWelcome({
  server,
  view,
  openChat,
  returnToRoom,
  manage,
}: {
  server: ServerSummary
  view: ServerView
  openChat: (id: string) => void
  returnToRoom: (id: string) => void
  manage?: () => void
}) {
  const [live, setLive] = useState<Publication | null>(null)
  useSettingsUpdates<Publication>({
    server: server.id,
    kind: 'welcomePageChanged',
    read: welcomePage,
    enabled: server.status.kind === 'connected',
    busy: false,
    dirty: false,
    revision: undefined,
    revisionOf: (s) => s.revision,
    loaded: setLive,
    failed: () => {},
  })
  const connected = server.status.kind === 'connected'
  const inVoice = useVoiceStore((s) => !!s.active || !!s.recovery)
  const footer = !inVoice && connected && <WelcomeTools />
  const props = { server, view, openChat, returnToRoom, connected }
  return live && hasContent(live.page) ? (
    <WelcomeContent {...live} server={server} view={view} openChat={openChat}>
      <Overview {...props} server={server.id} publishedShortcuts={live.page.shortcuts} />
      {footer}
    </WelcomeContent>
  ) : (
    <DefaultWelcome {...props} manage={manage}>
      {footer}
    </DefaultWelcome>
  )
}

function WelcomeTools() {
  const [open, setOpen] = useState(false)
  return (
    <footer className="overview-tools">
      <button onClick={() => setOpen(true)}>
        <Headphones size={18} /> Check your headset
      </button>
      <button onClick={() => openSettings('startup')}>
        <Settings size={18} /> Startup settings
      </button>
      {open && <HeadsetCheck onClose={() => setOpen(false)} onComplete={dismissHeadsetCheck} />}
    </footer>
  )
}

export function DefaultWelcome({
  server,
  view,
  manage,
  children,
  ...props
}: {
  server: ServerSummary
  view: ServerView
  openChat?: (id: string) => void
  returnToRoom?: (id: string) => void
  connected?: boolean
  manage?: () => void
  children?: ReactNode
}) {
  const name = serverName(server)
  return (
    <section className="server-welcome" aria-label={'Welcome to ' + name}>
      <img src={welcome} alt="" className="overview-cover" />
      <div className="overview-title">
        <h2 aria-label={'Welcome to ' + name}>{name}</h2>
        {manage && (
          <button aria-label="Server settings" title="Server settings" onClick={manage}>
            <Settings size={18} />
          </button>
        )}
      </div>
      {view.channels.some((c) => c.kind === 2 || c.roomChat) ? (
        <Overview {...props} view={view} server={server.id} />
      ) : (
        <NoChannels server={server.id} preview={!props.openChat} />
      )}
      {children}
    </section>
  )
}

function NoChannels({ server, preview }: { server: string; preview: boolean }) {
  const servers = useAppStore((s) => s.servers)
  const others = servers.filter((s) => s.id !== server)
  const addServer = () => useAppStore.getState().setConnectOpen(true)
  return (
    <>
      <h3>No channels available</h3>
      <p>
        There are no channels you can open on this server. Ask a server admin for access, or switch
        servers.
      </p>
      {preview ? null : others.length ? (
        <ActionMenu
          label="Switch server"
          className="button secondary"
          actions={[
            ...others.map((s) => ({
              label: serverName(s),
              onSelect: () => useAppStore.getState().selectServer(s.id),
            })),
            { label: 'Add server', divider: true, onSelect: addServer },
          ]}
        >
          Switch server <ChevronDown size={16} />
        </ActionMenu>
      ) : (
        <button className="button secondary" onClick={addServer}>
          Connect to another server
        </button>
      )}
    </>
  )
}
