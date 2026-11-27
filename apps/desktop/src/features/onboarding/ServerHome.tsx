import { useState } from 'react'
import type { AudioSettingsFocus } from '../settings/audio/AudioSettings'
import { openSettings } from '../settings/navigation'
import { getSnapshot, removeServer, reorderServers } from '../../lib/api'
import { useAppStore } from '../../store/app-store'
import { friendlyError } from './validation'
import { ServerNotices } from './ServerNotices'
import { SavedServerConnection } from './SavedServerConnection'

export function ServerHome() {
  const servers = useAppStore((s) => s.servers)
  const selectedServerId = useAppStore((s) => s.selectedServerId)
  const setConnectOpen = useAppStore((s) => s.setConnectOpen)
  const hydrate = useAppStore((s) => s.hydrate)
  const server = servers.find((s) => s.id === selectedServerId)
  const offline = server?.status.kind === 'disconnected' || server?.status.kind === 'failed'
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [removing, setRemoving] = useState<string | null>(null)
  function showSettings(button: HTMLButtonElement, destination: AudioSettingsFocus | 'general') {
    button.focus()
    if (destination === 'general') openSettings('profile')
    else openSettings('audio', { audioFocus: destination })
  }

  async function change(action: () => Promise<void>) {
    setBusy(true)
    setError('')
    try {
      await action()
      hydrate((await getSnapshot()).servers)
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
    <main className="server-home">
      <header className="server-home-heading">
        <h1>{server?.label ?? 'A place for your people'}</h1>
        <button
          className="button secondary"
          onClick={(e) => showSettings(e.currentTarget, 'general')}
        >
          Personal settings
        </button>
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
            {server.host}:{server.port}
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
          {offline && <SavedServerConnection key={server.id} server={server} />}
          {server.status.kind === 'connecting' && <p role="status">Connecting to the server…</p>}
          <section className="setup-checklist" aria-labelledby="setup-title">
            <h2 id="setup-title">Before your first voice chat</h2>
            <ol>
              <li>
                {server.status.kind === 'connected'
                  ? '✓ Connected to your server'
                  : 'Connect to your server'}
              </li>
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
            <p>
              Connect to browse channels and join voice. Configure your devices and talking mode
              before joining.
            </p>
          </section>
          <section className="server-management" aria-label="Manage server">
            <h2>Manage server</h2>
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
                  Remove {server.label}? This disconnects you and forgets the saved session on this
                  computer. Your account stays on the server.
                </p>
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
            )}
          </section>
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
