import { ServerPasswordDialog } from './ServerPasswordDialog'
import { passwordProblem, type PasswordInput, type PasswordProblem } from './serverPassword'
import { useEffect, useRef, useState } from 'react'
import type { ApiError, ServerSummary } from '../../lib/bindings'
import { useAppStore } from '../../store/app-store'
import { friendlyError } from './validation'
import { recoveryIntent } from './joinFlow'
import { membership, useStartupPreference } from '../startup/preference'
import { serverName } from '../../lib/serverName'
import { serverStop, type ServerStop } from './server-check'
import { ConnectionStopped } from './ServerChecks'
import { reconnect } from './reconnect'
import { connectionReason, type Reason } from './connectionFailure'
import { ConnectionHelp } from './ConnectionHelp'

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
  const interrupted = server.status.kind === 'failed' ? server.status.passwordError : undefined
  const resumeProfile = interrupted ? server.connectedProfileId : undefined
  const profileId = resumeProfile ?? server.profileSelection?.defaultId ?? 'primary'
  const profile = server.profileSelection?.memberships.find((m) => m.profileId === profileId)
  const [problem, setProblem] = useState<PasswordProblem | undefined>(() =>
    passwordProblem('server_' + interrupted),
  )
  const connecting = useRef(false)
  const [stopped, setStopped] = useState<ServerStop>()
  const firstAction = useRef<HTMLButtonElement>(null)
  const [issue, setIssue] = useState<Reason>()
  const [pending, setPending] = useState(false)
  const [error, setError] = useState('')
  // A different selected server or membership unmounts this attempt.
  // Do not open a sign-in dialog for its late error.
  useEffect(
    () => () => {
      connecting.current = false
    },
    [],
  )
  function signInOptions() {
    useAppStore.getState().setConnectOpen(true, server)
  }
  async function enter(password?: PasswordInput) {
    if (connecting.current) return
    connecting.current = true
    setPending(true)
    setIssue(undefined)
    setError('')
    const { profileUsername } = server
    try {
      if (!resumeProfile && server.profileSelection && !server.profileSelection.defaultId) {
        useAppStore.getState().setConnectOpen(true, server, false, 'pick')
        return
      }
      const result = await reconnect(server, undefined, password, resumeProfile)
      useAppStore.getState().applyReconnectResult(result)
    } catch (e) {
      const app = useAppStore.getState()
      if (!connecting.current || app.selectedServerId !== server.id || app.connectOpen) return
      const failure = e as Partial<ApiError> | null
      const challenge = passwordProblem(failure?.code, !!password)
      setProblem(challenge)
      if (challenge) return
      const intent = recoveryIntent(failure?.code)
      const reason = serverStop(failure)
      const problem = connectionReason(failure?.code)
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
      } else if (problem) {
        setIssue(problem)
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
  if (issue)
    return (
      <section className="saved-server-connection" aria-label="Connect to saved server">
        <ConnectionHelp
          step="saved"
          reason={issue}
          retry={() => void enter()}
          back={() => {
            setIssue(undefined)
            queueMicrotask(() => firstAction.current?.focus())
          }}
        />
      </section>
    )
  return (
    <section className="saved-server-connection" aria-label="Connect to saved server">
      {problem && (
        <ServerPasswordDialog
          server={serverName(server)}
          target={server}
          profile={profile?.name ?? profileName ?? server.profileUsername ?? 'Your profile'}
          username={profile?.username}
          saved={{ serverId: server.id, profileId }}
          problem={problem}
          pending={pending}
          submit={(input) => void enter(input)}
          back={() => setProblem(undefined)}
        />
      )}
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
        <button
          ref={firstAction}
          className="button primary"
          disabled={pending}
          onClick={() => void enter()}
        >
          {pending
            ? 'Connecting…'
            : resumeProfile && profile
              ? `Connect as ${profile.name}`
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
