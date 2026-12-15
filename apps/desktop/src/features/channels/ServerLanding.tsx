import { useState } from 'react'
import type { ServerView } from '../../lib/generated/ServerView'
import { welcomePage, hasContent, type Publication } from '../welcome/model'
import { WelcomeContent } from '../welcome/WelcomeContent'
import { useSettingsUpdates } from '../admin/useSettingsUpdates'
import { ChevronDown } from 'lucide-react'
import { ActionMenu } from '../../components/ActionMenu'
import { ServerMark } from '../../components/ServerIdentity'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import { useAppStore } from '../../store/app-store'
import { serverName } from '../../lib/serverName'

export function ServerWelcome({
  server,
  view,
  openChat,
  hasVoice,
  hasText,
  openChannels,
}: {
  server: ServerSummary
  view: ServerView
  openChat: (id: string) => void
  hasVoice: boolean
  hasText: boolean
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
  if (live && hasContent(live.page))
    return <WelcomeContent {...live} server={server} view={view} openChat={openChat} />
  return (
    <DefaultWelcome
      server={server}
      hasText={hasText}
      hasVoice={hasVoice}
      openChannels={openChannels}
    />
  )
}

export function DefaultWelcome({
  server,
  hasVoice,
  hasText,
  openChannels,
}: {
  server: ServerSummary
  hasVoice: boolean
  hasText: boolean
  openChannels?: () => void
}) {
  const name = serverName(server)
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
            {hasVoice
              ? 'You’re connected. Choose a room name to join voice or use the chat bubble to read messages without joining.'
              : 'You’re connected. Choose a text channel to read messages.'}
          </p>
          <button
            disabled={!openChannels}
            className="button secondary welcome-browse"
            onClick={openChannels}
          >
            Open Channels
          </button>
        </>
      ) : (
        <NoChannels server={server.id} preview={!openChannels} />
      )}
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
