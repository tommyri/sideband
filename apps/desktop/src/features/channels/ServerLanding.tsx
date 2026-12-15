import { ChevronDown } from 'lucide-react'
import { ActionMenu } from '../../components/ActionMenu'
import { ServerMark } from '../../components/ServerIdentity'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import { useAppStore } from '../../store/app-store'
import { serverName } from '../../lib/serverName'

export function ServerWelcome({
  server,
  hasVoice,
  hasText,
  openChannels,
}: {
  server: ServerSummary
  hasVoice: boolean
  hasText: boolean
  openChannels: () => void
}) {
  const name = serverName(server)
  return (
    <section className="server-welcome" aria-labelledby="welcome-title">
      <ServerMark
        key={server.appearance?.revision}
        name={name}
        target={server}
        hasPublicIcon={!!server.appearance?.hasPublicIcon}
      />
      <h2 id="welcome-title">Welcome to {name}</h2>
      {hasVoice || hasText ? (
        <>
          <p>
            {hasVoice
              ? 'You’re connected. Choose a room name to join voice or use the chat bubble to read messages without joining.'
              : 'You’re connected. Choose a text channel to read messages.'}
          </p>
          <button className="button secondary welcome-browse" onClick={openChannels}>
            Open Channels
          </button>
        </>
      ) : (
        <NoChannels server={server.id} />
      )}
    </section>
  )
}

function NoChannels({ server }: { server: string }) {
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
      {others.length ? (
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
