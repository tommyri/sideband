import { useEffect, useRef, useState, type ReactNode } from 'react'
import { X } from 'lucide-react'
import type { ProbeInput } from '../../lib/bindings'
import type { Invitation } from './app-links'
import type { ServerStop } from './server-check'
import { DEFAULT_PORT, groupedFingerprint, parseAddress } from './validation'

export function JoinHeader({
  profile,
  disabled,
  close,
}: {
  profile?: boolean
  disabled?: boolean
  close: () => void
}) {
  return (
    <header className="join-header">
      <span className="join-brand">
        <img src="/brand/sideband-mark.svg" alt="" width="28" height="28" />
        Sideband
      </span>
      <ol aria-label="Joining a server">
        {['Server', 'Profile', 'Welcome'].map((label, i) => (
          <li key={label} aria-current={(profile ? 1 : 0) === i ? 'step' : undefined}>
            {label}
          </li>
        ))}
      </ol>
      <button
        type="button"
        className="join-close"
        aria-label="Close"
        disabled={disabled}
        onClick={close}
      >
        <X size={18} />
      </button>
    </header>
  )
}

function Address({ target, review }: { target: ProbeInput; review?: boolean }) {
  const { host, port, httpsPort } = target
  return (
    <div className="join-destination">
      <strong dir="ltr">{host.includes(':') ? '[' + host + ']' : host}</strong>
      {(review || port !== DEFAULT_PORT || httpsPort !== port) && (
        <p>
          Voice port {port}&emsp;·&emsp;HTTPS port {httpsPort}
        </p>
      )}
      {review && (
        <p role="status" className="join-invite-included">
          Invitation code included
        </p>
      )}
    </div>
  )
}

export function InvitationReview({ invitation }: { invitation: Invitation }) {
  return (
    <>
      <Address target={parseAddress(invitation.address, invitation.httpsPort)} review />
      <p className="join-check-note">Check the server’s identity before choosing a profile.</p>
    </>
  )
}

function Fingerprint({ label, value }: { label: string; value: string }) {
  return (
    <div className="join-fingerprint">
      <strong>{label}</strong>
      <code>{groupedFingerprint(value)}</code>
    </div>
  )
}

export function FirstTrust({ target, fingerprint }: { target: ProbeInput; fingerprint: string }) {
  const [expanded, setExpanded] = useState(false)
  return (
    <>
      <Address target={target} />
      <p className="join-trust-hint">
        We’ll remember this server on this computer and stop if its identity changes.
      </p>
      <button
        className="join-secondary"
        type="button"
        aria-expanded={expanded}
        onClick={() => setExpanded(!expanded)}
      >
        {expanded ? 'Hide security details' : 'Security details'}
      </button>
      {expanded && <Fingerprint label="Server fingerprint (SHA-256)" value={fingerprint} />}
    </>
  )
}

function ReviewDialog({
  title,
  description,
  address,
  children,
  close,
}: {
  title: string
  description: string
  address?: string
  children: ReactNode
  close: () => void
}) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const dialog = ref.current!
    dialog.showModal()
    return () => dialog.close()
  }, [])
  useEffect(() => {
    ref.current?.querySelector<HTMLElement>('.join-primary')?.focus()
  }, [title])
  return (
    <dialog
      ref={ref}
      className="join-server"
      data-first=""
      aria-labelledby="review-title"
      onCancel={(e) => {
        e.preventDefault()
        close()
      }}
    >
      <JoinHeader close={close} />
      <div className="join-scroll">
        <div className="join-content join-review" data-stopped={!!address || undefined}>
          {address && <p dir="ltr">{address}</p>}
          <h2 id="review-title">{title}</h2>
          <p className="join-intro">{description}</p>
          {children}
        </div>
      </div>
    </dialog>
  )
}

export function ReplaceInvitation({
  current,
  next,
  keep,
  replace,
}: {
  current: string
  next: string
  keep: () => void
  replace: () => void
}) {
  return (
    <ReviewDialog
      title="Replace your current invitation?"
      description="You already have an invitation open. Replacing it will discard its code and any verification in progress."
      close={keep}
    >
      <dl className="join-destination">
        <dt>Current</dt>
        <dd dir="ltr">{current}</dd>
        <dt>New</dt>
        <dd dir="ltr">{next}</dd>
      </dl>
      <div className="join-actions">
        <button type="button" className="join-primary" onClick={keep}>
          Keep current
        </button>
        <button type="button" className="join-secondary" onClick={replace}>
          Replace invitation
        </button>
      </div>
    </ReviewDialog>
  )
}

const explanations = {
  changed: [
    'This server’s identity changed',
    'This might be a different server. Check with your host before trying to connect again.',
  ],
  mismatch: [
    'The server doesn’t match your invite',
    'We stopped before sharing your invitation code. Ask your friend for a new invitation in a chat you trust.',
  ],
  domain: [
    'We couldn’t verify this address',
    'Sideband stopped the connection. Check the address with your host or try again later.',
  ],
  details: [
    'Server identity changed',
    'Check with your host in a conversation you trust. Your saved identity has stayed the same.',
  ],
} as const

export function ConnectionStopped({
  reason,
  address,
  close,
}: {
  reason: ServerStop
  address: string
  close: () => void
}) {
  const [details, setDetails] = useState(false)
  const [title, description] = explanations[details ? 'details' : reason.kind]
  const back = details ? () => setDetails(false) : close
  const changed = reason.kind === 'changed' && reason.saved && reason.received
  return (
    <ReviewDialog title={title} description={description} address={address} close={back}>
      {details && changed && (
        <>
          <Fingerprint label="Saved fingerprint" value={reason.saved!} />
          <Fingerprint label="Fingerprint received" value={reason.received!} />
        </>
      )}
      <div className="join-actions">
        <button type="button" className="join-primary" onClick={back}>
          {!details && reason.kind === 'changed' ? 'Stay disconnected' : 'Back'}
        </button>
        {changed && !details && (
          <button type="button" className="join-secondary" onClick={() => setDetails(true)}>
            Security details
          </button>
        )}
      </div>
    </ReviewDialog>
  )
}
