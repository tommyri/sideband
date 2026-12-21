import { forgetServerPassword } from './serverPassword'
import { useState } from 'react'
import type { AudioSettingsFocus } from '../settings/audio/AudioSettings'
import { openSettings } from '../settings/navigation'
import { removeServer, reorderServers } from '../../lib/api'
import { refreshServers, useAppStore } from '../../store/app-store'
import { friendlyError } from './validation'
import { ServerNotices } from './ServerNotices'
import { ActionMenu } from '../../components/ActionMenu'
import { MoreHorizontal } from 'lucide-react'
import { DefaultProfileDialog } from './ServerProfiles'
import { RenameServerDialog } from './RenameServerDialog'
import { serverName } from '../../lib/serverName'
import { SavedServerConnection } from './SavedServerConnection'

export function ServerHome() {
  const servers = useAppStore((s) => s.servers)
  const selectedServerId = useAppStore((s) => s.selectedServerId)
  const setConnectOpen = useAppStore((s) => s.setConnectOpen)
  const server = servers.find((s) => s.id === selectedServerId)
  const selection = server?.profileSelection
  const profile = selection?.memberships.find((m) => m.profileId === selection.defaultId)
  const offline = server?.status.kind === 'disconnected' || server?.status.kind === 'failed'
  const [forgot, setForgot] = useState<string>()
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [defaultServer, setDefaultServer] = useState<string | null>(null)
  const [renaming, setRenaming] = useState<string | null>(null)
  const [removing, setRemoving] = useState<string | null>(null)
  function showSettings(button: HTMLButtonElement, destination: AudioSettingsFocus) {
    button.focus()
    openSettings('audio', { audioFocus: destination })
  }

  async function change(action: () => Promise<void>) {
    setBusy(true)
    setError('')
    try {
      await action()
      await refreshServers()
      setRemoving(null)
    } catch (e) {
      setError(friendlyError(e))
    } finally {
      setBusy(false)
    }
  }
  function move(delta: number) {
    if (!server) return
    const ids = servers.map((s) => s.id)
    const index = ids.indexOf(server.id)
    const other = ids[index + delta]
    if (!other) return
    ids[index + delta] = server.id
    ids[index] = other
    void change(() => reorderServers(ids))
  }
  return (
    <main className={offline ? 'server-home startup-connection' : 'server-home'}>
      {offline && <p>Servers</p>}
      <header className="server-home-heading">
        <h1>{server ? serverName(server) : 'A place for your people'}</h1>
        {server && (
          <ActionMenu
            label={`Server menu for ${serverName(server)}`}
            className="button secondary"
            actions={[
              { label: 'Rename…', onSelect: () => setRenaming(server.id) },
              { label: 'Default profile…', onSelect: () => setDefaultServer(server.id) },
            ]}
          >
            <MoreHorizontal size={18} />
          </ActionMenu>
        )}
        {server && renaming === server.id && (
          <RenameServerDialog server={server} close={() => setRenaming(null)} />
        )}
        {server && defaultServer === server.id && (
          <DefaultProfileDialog server={server} close={() => setDefaultServer(null)} />
        )}
      </header>
      {!server ? (
        <>
          <p>Add the server address and invite shared by your friends.</p>
          <button
            className="button primary"
            onClick={(event) => {
              event.currentTarget.focus()
              setConnectOpen(true)
            }}
          >
            Add your first server
          </button>
        </>
      ) : (
        <>
          <p>
            {(server.deviceName || server.localName) && `${server.label} · `}
            {server.host}:{server.port}
            {profile && ` · ${profile.name}`}
          </p>
          <p className="server-connection-status">
            <span className={`status-dot ${server.status.kind}`} aria-hidden="true" />
            {server.status.kind}
          </p>
          {server.status.kind === 'reconnecting' && (
            <p className="connection-banner" role="status">
              Connection lost. Reconnecting automatically (attempt {server.status.attempt})…
            </p>
          )}
          {server.status.kind === 'failed' && (
            <p className="form-error" role="alert">
              Connection ended: {server.status.message.replace(/\.$/, '')}.
            </p>
          )}
          <ServerNotices server={server.id} />
          {offline && (
            <SavedServerConnection
              key={[server.id, server.httpsPort, server.profileUsername, selection?.revision].join(
                ':',
              )}
              server={server}
              profileName={profile?.name}
            />
          )}
          {server.status.kind === 'connecting' && <p role="status">Connecting to the server…</p>}
          <details className="setup-checklist" open={!offline}>
            <summary>Audio setup</summary>
            <ol>
              <li>
                <button onClick={(e) => showSettings(e.currentTarget, 'microphone')}>
                  Pick your microphone and output
                </button>
              </li>
              <li>
                <button onClick={(e) => showSettings(e.currentTarget, 'talkingMode')}>
                  Choose a push-to-talk key or voice activation
                </button>
              </li>
            </ol>
          </details>
          <details className="server-management">
            <summary>Manage saved server</summary>
            {selection?.memberships
              .filter((m) => m.passwordSaved)
              .map((m) => (
                <section key={m.profileId}>
                  <h3>Server password</h3>
                  <p>Saved for {m.name} on this computer.</p>
                  <p>Forgetting it keeps your profile and membership.</p>
                  <button
                    className="button secondary"
                    disabled={busy}
                    onClick={() =>
                      void change(async () => {
                        await forgetServerPassword(server.id, m.profileId)
                        setForgot(server.id)
                      })
                    }
                  >
                    Forget password
                  </button>
                </section>
              ))}
            {forgot === server.id && <p role="status">Password forgotten on this computer.</p>}
            <div className="dialog-actions">
              {servers.length > 1 && (
                <>
                  <button
                    className="button secondary"
                    disabled={busy || servers[0]?.id === server.id}
                    onClick={() => move(-1)}
                  >
                    Move earlier
                  </button>
                  <button
                    className="button secondary"
                    disabled={busy || servers.at(-1)?.id === server.id}
                    onClick={() => move(1)}
                  >
                    Move later
                  </button>
                </>
              )}
              <button
                className="button secondary"
                disabled={busy}
                onClick={() => setRemoving(server.id)}
              >
                Remove server
              </button>
            </div>
            {removing === server.id && (
              <div role="group" aria-label="Confirm removal">
                <p>
                  Remove {serverName(server)}? This disconnects you and forgets the saved session on
                  this computer. Your account stays on the server.
                </p>
                <div className="dialog-actions">
                  <button
                    className="button secondary"
                    disabled={busy}
                    onClick={() => setRemoving(null)}
                  >
                    Keep server
                  </button>
                  <button
                    className="button primary danger"
                    disabled={busy}
                    onClick={() => void change(() => removeServer(server.id))}
                  >
                    Confirm removal
                  </button>
                </div>
              </div>
            )}
          </details>
        </>
      )}
      {error && (
        <p role="alert" className="form-error">
          {error}
        </p>
      )}
    </main>
  )
}
