import { useEffect, useRef, useState } from 'react'
import type { ServerSummary } from '../../lib/bindings'
import { serverName } from '../../lib/serverName'
import { useAppStore } from '../../store/app-store'
import { groupedFingerprint } from '../onboarding/validation'
import { launch, stopLaunch, useLaunch, type Launch } from './launch'
import { useStartupPreference } from './preference'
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
    case 'offline':
      return {
        status: 'Server unavailable',
        title: `Can’t reach ${server}.`,
        hint: 'Check your connection or ask the host whether the server is online.',
        action: 'Try again',
      }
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
        title: `${server}’s certificate changed.`,
        hint: 'Automatic connection stopped. Check the new fingerprint with your host before signing in.',
        action: 'Review fingerprint',
      }
    case 'stopped':
      return {
        status: 'Disconnected',
        title: `Verify ${server} before connecting.`,
        hint: 'You’re signed out. Ask the host for the new fingerprint before you reconnect.',
        action: 'Review fingerprint',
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
      <section className="saved-server-connection" aria-labelledby="launch-title">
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
              Cancel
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
        {error && <p role="alert">{error}</p>}
      </section>
      {review && 'fingerprint' in phase && (
        <VerifyServer
          fingerprint={phase.fingerprint}
          server={name}
          close={() => setReview(false)}
          confirm={() => {
            setReview(false)
            void launch(server, phase.fingerprint)
          }}
        />
      )}
    </main>
  )
}

function VerifyServer({
  fingerprint,
  server,
  close,
  confirm,
}: {
  fingerprint: string
  server: string
  close: () => void
  confirm: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [checked, setChecked] = useState(false)
  useEffect(() => {
    const node = dialog.current!
    node.showModal()
    return () => node.close()
  }, [])
  return (
    <dialog
      ref={dialog}
      className="join-server startup-verify"
      data-first=""
      aria-labelledby="trust-title"
      onCancel={close}
    >
      <header className="join-header">
        <div className="join-brand">
          <img src="/brand/sideband-mark.svg" width="28" height="28" alt="" /> Sideband
        </div>
      </header>
      <div className="join-scroll">
        <div className="join-content">
          <h2 id="trust-title">Check the new fingerprint</h2>
          <p className="join-intro">
            {server}’s certificate changed. Ask your host for the new fingerprint in a conversation
            you already trust.
          </p>
          <div className="join-fingerprint">
            <strong>SHA-256 fingerprint</strong>
            <code>{groupedFingerprint(fingerprint)}</code>
          </div>
          <label className="join-compare">
            <input
              type="checkbox"
              checked={checked}
              onChange={(event) => setChecked(event.target.checked)}
            />
            I compared the fingerprint and it matches.
          </label>
          <div className="join-actions">
            <button className="join-primary" disabled={!checked} onClick={confirm}>
              Trust and connect
            </button>
            <button className="join-link" onClick={close}>
              Back
            </button>
          </div>
          <p>If it differs, go back and contact your host before signing in.</p>
        </div>
      </div>
    </dialog>
  )
}
