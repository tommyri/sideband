import { useState } from 'react'
import type { ApiError, ServerSummary } from '../../lib/bindings'
import { useAppStore } from '../../store/app-store'
import { friendlyError } from './validation'
import { reconnect } from './reconnect'

export function SavedServerConnection({ server }: { server: ServerSummary }) {
  const [pending, setPending] = useState(false)
  const [error, setError] = useState('')
  function signInOptions() {
    useAppStore.getState().setConnectOpen(true, server)
  }
  async function enter() {
    if (pending) return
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
      if (failure?.fingerprint) {
        app.setConnectOpen(true, server, true)
      } else if (
        server.profileSelection &&
        [
          'profile_choice_changed',
          'profile_missing',
          'membership_missing',
          'profile_locked',
          'server_1',
          'membership_changed',
        ].includes(failure?.code ?? '')
      ) {
        const intent =
          failure?.code === 'profile_choice_changed'
            ? 'pick'
            : ['server_1', 'membership_changed'].includes(failure?.code ?? '')
              ? 'declined'
              : 'missing'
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
      setPending(false)
    }
  }
  return (
    <section className="saved-server-connection" aria-label="Connect to saved server">
      <h2>Connect to see text channels and voice rooms.</h2>
      <p>
        {server.profileUsername
          ? 'Your membership is saved on this computer.'
          : 'This server is saved on this computer.'}
      </p>
      <div className="saved-server-actions">
        <button className="button primary" disabled={pending} onClick={() => void enter()}>
          {pending
            ? 'Connecting…'
            : server.profileSelection && !server.profileSelection.defaultId
              ? 'Connect'
              : server.profileUsername
                ? `Connect as ${server.profileUsername}`
                : 'Connect to server'}
        </button>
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
      {error && <p role="alert">{error}</p>}
    </section>
  )
}
