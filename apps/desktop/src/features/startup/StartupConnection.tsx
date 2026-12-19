import { ServerPasswordDialog } from '../onboarding/ServerPasswordDialog'
import { useEffect, useState } from 'react'
import type { ServerSummary } from '../../lib/bindings'
import { serverName } from '../../lib/serverName'
import { useAppStore } from '../../store/app-store'
import { ConnectionStopped } from '../onboarding/ServerChecks'
import { ConnectionHelp } from '../onboarding/ConnectionHelp'
import { launch, stopLaunch, useLaunch, type Launch } from './launch'
import { membership, useStartupPreference } from './preference'
import '../onboarding/onboarding.css'
import './startup.css'

type Props = { server: ServerSummary; current: Launch }

function connectionCopy(server: string, { name, phase }: Launch) {
  switch (phase.kind) {
    case 'connecting':
      return {
        status: 'Connecting…',
        title: `Opening ${server} as ${name}…`,
        hint: 'Sideband will open Welcome. Your microphone stays off.',
        action: 'Cancel',
      }
    case 'cancelled':
      return {
        status: 'Disconnected',
        title: 'Automatic connection cancelled.',
        hint: 'You can connect manually now. Sideband will try again next time you start it.',
        action: `Connect as ${name}`,
      }
    case 'password':
      return { status: 'Server password required' }
    case 'trouble':
      return { status: 'Auto-connect failed' }
    case 'locked':
      return {
        status: 'Profile locked',
        title: `Unlock ${name} to continue.`,
        hint: 'Unlock your system keyring and try again. Sideband won’t switch to another profile.',
        action: 'Try again',
      }
    case 'verify':
      return {
        status: 'Verification required',
        title:
          phase.reason.kind === 'domain'
            ? 'We couldn’t verify this address'
            : `${server}’s identity changed`,
        hint: 'Sideband stopped before signing you in. Check with your host.',
        action: 'Review change',
      }
    case 'stopped':
      return {
        status: 'Disconnected',
        title: 'You’re disconnected',
        hint: 'Ask your host why the server changed before reconnecting.',
        action: 'Review change',
      }
    case 'failure':
      return {
        status: 'Disconnected',
        title: 'Automatic connection stopped.',
        hint: phase.message,
        action: 'Sign-in options',
      }
  }
}

export function StartupConnection({ server, current }: Props) {
  const [review, setReview] = useState(false)
  const { phase } = current
  const { select, error } = useStartupPreference()
  const name = serverName(server)
  const { status, title, hint, action } = connectionCopy(name, current)
  useEffect(() => {
    if (phase.kind !== 'connecting') return
    const cancel = (event: KeyboardEvent) => {
      if (
        event.key === 'Escape' &&
        !event.defaultPrevented &&
        !document.querySelector('dialog[open], [role="menu"]')
      )
        stopLaunch(true)
    }
    window.addEventListener('keydown', cancel)
    return () => window.removeEventListener('keydown', cancel)
  }, [phase.kind])
  if (phase.kind === 'password')
    return (
      <ServerPasswordDialog
        server={name}
        target={server}
        profile={current.name}
        username={membership(server, current.target)?.username}
        saved={{ serverId: server.id, profileId: current.target.profileId }}
        problem={phase.problem}
        submit={(input) => void launch(server, input)}
        back={() => stopLaunch()}
      />
    )
  function proceed() {
    switch (phase.kind) {
      case 'connecting':
        return stopLaunch(true)
      case 'stopped':
        useLaunch.setState({ current: { ...current, phase: { ...phase, kind: 'verify' } } })
        return setReview(true)
      case 'verify':
        return setReview(true)
      case 'failure':
        return useAppStore.getState().setConnectOpen(true, server)
      default:
        void launch(server)
    }
  }
  return (
    <main className="server-home startup-connection">
      <p>Servers</p>
      <h1>{name}</h1>
      <p>
        {server.host}:{server.port} · {current.name}
      </p>
      <p className="server-connection-status" role="status">
        <span className={`status-dot ${phase.kind}`} aria-hidden="true" />
        {status}
      </p>
      <section
        className="saved-server-connection"
        aria-labelledby={phase.kind === 'trouble' ? undefined : 'launch-title'}
      >
        {phase.kind === 'trouble' ? (
          <ConnectionHelp
            step="startup"
            reason={phase.reason}
            retry={proceed}
            back={() => stopLaunch(true)}
            turnOff={() => select(null)}
          />
        ) : (
          <>
            <h2 id="launch-title">{title}</h2>
            <p>{hint}</p>
            <div className="saved-server-actions">
              <button className="button primary" onClick={proceed}>
                {action}
              </button>
              {phase.kind === 'verify' ? (
                <button
                  className="button secondary"
                  onClick={() =>
                    useLaunch.setState({
                      current: { ...current, phase: { ...phase, kind: 'stopped' } },
                    })
                  }
                >
                  Stay disconnected
                </button>
              ) : (
                phase.kind !== 'connecting' &&
                phase.kind !== 'stopped' && (
                  <button className="button secondary" onClick={() => select(null)}>
                    Turn off auto-connect
                  </button>
                )
              )}
            </div>
          </>
        )}
        {error && <p role="alert">{error}</p>}
      </section>
      {review && phase.kind === 'verify' && (
        <ConnectionStopped
          reason={phase.reason}
          address={server.host}
          close={() => {
            setReview(false)
            useLaunch.setState({ current: { ...current, phase: { ...phase, kind: 'stopped' } } })
          }}
        />
      )}
    </main>
  )
}
