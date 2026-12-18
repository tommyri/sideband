import { useState, type ReactNode } from 'react'
import type { ServerView } from '../../lib/generated/ServerView'
import { welcomePage, hasContent, generalChannel, type Publication } from '../welcome/model'
import { StartupChoice } from '../welcome/StartupChoice'
import { WelcomeContent } from '../welcome/WelcomeContent'
import { useSettingsUpdates } from '../admin/useSettingsUpdates'
import { ChevronDown, Headphones } from 'lucide-react'
import { HeadsetCheck } from '../settings/audio/HeadsetCheck'
import { dismissHeadsetCheck, useHeadsetOffer } from '../settings/audio/headsetOffer'
import { ActionMenu } from '../../components/ActionMenu'
import { ServerMark } from '../../components/ServerIdentity'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import { useAppStore } from '../../store/app-store'
import { serverName } from '../../lib/serverName'

export function ServerWelcome({
  server,
  view,
  openChat,
  openChannels,
}: {
  server: ServerSummary
  view: ServerView
  openChat: (id: string) => void
  openChannels: () => void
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
  const choice = (
    <>
      {server.status.kind === 'connected' && <HeadsetOffer />}
      <StartupChoice server={server} view={view} />
    </>
  )
  return live && hasContent(live.page) ? (
    <WelcomeContent {...live} server={server} view={view} openChat={openChat}>
      {choice}
    </WelcomeContent>
  ) : (
    <DefaultWelcome server={server} view={view} openChat={openChat} openChannels={openChannels}>
      {choice}
    </DefaultWelcome>
  )
}

function HeadsetOffer() {
  const offered = useHeadsetOffer()
  const [open, setOpen] = useState(false)
  if (!offered) return null
  return (
    <div className="welcome-headset">
      <span>
        <Headphones aria-hidden="true" size={18} /> Before your first call
      </span>
      <button className="button secondary" onClick={() => setOpen(true)}>
        Check your headset
      </button>
      <button className="button" onClick={dismissHeadsetCheck}>
        Dismiss
      </button>
      {open && <HeadsetCheck onClose={() => setOpen(false)} onComplete={dismissHeadsetCheck} />}
    </div>
  )
}

export function DefaultWelcome({
  server,
  view,
  openChat,
  openChannels,
  children,
}: {
  server: ServerSummary
  view: ServerView
  openChat?: (id: string) => void
  openChannels?: () => void
  children?: ReactNode
}) {
  const name = serverName(server)
  const hasVoice = view.channels.some((c) => c.kind === 3)
  const hasText = view.channels.some((c) => c.kind === 2)
  const general = generalChannel(view.channels)
  return (
    <section className="server-welcome" aria-label={'Welcome to ' + name}>
      <ServerMark
        key={server.appearance?.revision}
        name={name}
        target={server}
        hasPublicIcon={!!server.appearance?.hasPublicIcon}
      />
      <h2>Welcome to {name}</h2>
      {hasVoice || hasText ? (
        <>
          <p>
            {general
              ? 'You’re connected. Open #general to say hello, or choose a channel.'
              : hasText
                ? 'You’re connected. Choose a text channel to read messages.'
                : 'You’re connected. Choose a room name to join voice or use the chat bubble to read messages without joining.'}
            {hasText && hasVoice && (
              <> Voice stays off until you choose a room name or Join voice.</>
            )}
          </p>
          <div className="welcome-actions">
            {general && (
              <button
                className="button primary"
                disabled={!openChat}
                onClick={() => openChat?.(general.id)}
              >
                Open #{general.name}
              </button>
            )}
            <button
              disabled={!openChannels}
              className="button secondary welcome-browse"
              onClick={openChannels}
            >
              Open Channels
            </button>
          </div>
        </>
      ) : (
        <NoChannels server={server.id} preview={!openChannels} />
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
