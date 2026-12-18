import { useRef, useState } from 'react'
import type { ApiError, ServerSummary } from '../../lib/bindings'
import { useAppStore } from '../../store/app-store'
import { friendlyError } from './validation'
import { recoveryIntent } from './joinFlow'
import { membership, useStartupPreference } from '../startup/preference'
import { serverName } from '../../lib/serverName'
import { serverStop, type ServerStop } from './server-check'
import { ConnectionStopped } from './ServerChecks'
import { reconnect } from './reconnect'

export function SavedServerConnection({
  server,
  profileName,
}: {
  server: ServerSummary
  profileName?: string
}) {
  const { preferred, select, error: preferenceError } = useStartupPreference()
  const servers = useAppStore((s) => s.servers)
  const target = servers.find((s) => s.id === preferred?.serverId)
  const member = target && preferred && membership(target, preferred)
  const connecting = useRef(false)
  const [stopped, setStopped] = useState<ServerStop>()
  const [pending, setPending] = useState(false)
  const [error, setError] = useState('')
  function signInOptions() {
    useAppStore.getState().setConnectOpen(true, server)
  }
  async function enter() {
    if (connecting.current) return
    connecting.current = true
    setPending(true)
    setError('')
    const { profileUsername } = server
    try {
      if (server.profileSelection && !server.profileSelection.defaultId) {
        useAppStore.getState().setConnectOpen(true, server, false, 'pick')
        return
      }
      const result = await reconnect(server)
      useAppStore.getState().applyReconnectResult(result)
    } catch (e) {
      const app = useAppStore.getState()
      if (app.selectedServerId !== server.id || app.connectOpen) return
      const failure = e as Partial<ApiError> | null
      const intent = recoveryIntent(failure?.code)
      const reason = serverStop(failure)
      if (reason) setStopped(reason)
      else if (failure?.fingerprint) {
        app.setConnectOpen(true, server, true)
      } else if (server.profileSelection && intent) {
        app.setConnectOpen(true, server, false, intent)
      } else if (
        !profileUsername &&
        (failure?.code === 'disconnected' || failure?.code === 'server_1')
      ) {
        signInOptions()
      } else {
        setError(
          profileUsername && failure?.code === 'server_1'
            ? 'The server declined your profile. Check with the server admin. If your account there was deleted, remove this server and join again.'
            : friendlyError(e),
        )
      }
    } finally {
      connecting.current = false
      setPending(false)
    }
  }
  return (
    <section className="saved-server-connection" aria-label="Connect to saved server">
      {stopped && (
        <ConnectionStopped
          reason={stopped}
          address={server.host}
          close={() => setStopped(undefined)}
        />
      )}
      <h2>Connect when you’re ready.</h2>
      <p>
        {target && member
          ? `Sideband will open ${serverName(target)} as ${member.name} next time you start it.`
          : 'You’ll open Welcome. Choose a channel or join voice whenever you like.'}
      </p>
      <div className="saved-server-actions">
        <button className="button primary" disabled={pending} onClick={() => void enter()}>
          {pending
            ? 'Connecting…'
            : server.profileSelection && !server.profileSelection.defaultId
              ? 'Connect'
              : server.profileUsername
                ? `Connect as ${profileName ?? server.profileUsername}`
                : 'Connect to server'}
        </button>
        {preferred && (
          <button className="button secondary" onClick={() => select(null)}>
            Turn off auto-connect
          </button>
        )}
        <button
          className="button secondary"
          disabled={pending}
          onClick={(event) => {
            event.currentTarget.focus()
            signInOptions()
          }}
        >
          Sign-in options
        </button>
      </div>
      {preferenceError && <p role="alert">{preferenceError}</p>}
      {error && <p role="alert">{error}</p>}
    </section>
  )
}
