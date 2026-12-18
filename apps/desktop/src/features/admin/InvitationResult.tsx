import { useTime } from '../display/time'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import type { CreatedInvite } from '../../lib/generated/CreatedInvite'
import {
  installationStep,
  invitationAddress,
  invitationInstruction,
  invitationLink,
} from '../onboarding/invitation-link'
import { DEFAULT_PORT, parseAddress } from '../onboarding/validation'

function localAddress(host: string) {
  const address = host.toLowerCase().replace(/\.$/, '')
  return (
    address === 'localhost' ||
    address.endsWith('.localhost') ||
    /^127\./.test(address) ||
    ['0.0.0.0', '::', '::1'].includes(address)
  )
}

type CopyKind = 'link' | 'invitation'

export function InvitationResult({
  server,
  invite,
  done,
}: {
  server: ServerSummary
  invite: CreatedInvite
  done: () => void
}) {
  const time = useTime()
  const { endpoint, code, identity } = invite
  const local = localAddress(endpoint.host)
  const [address, setAddress] = useState(() => {
    if (local) return ''
    const { host, port } = endpoint
    return (host.includes(':') ? `[${host}]` : host) + (port === DEFAULT_PORT ? '' : `:${port}`)
  })
  const [editing, setEditing] = useState(local)
  const [httpsPort, setHttpsPort] = useState(
    endpoint.httpsPort === endpoint.port ? '' : String(endpoint.httpsPort),
  )
  const [status, setStatus] = useState<{ kind: CopyKind; manual: boolean }>()
  const attempt = useRef(0)
  const manual = useRef<HTMLTextAreaElement>(null)
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => {
    heading.current?.focus()
  }, [])
  useLayoutEffect(() => {
    if (status?.manual) {
      manual.current?.focus()
      manual.current?.select()
    }
  }, [status])

  let serverAddress = ''
  let link = ''
  let problem = ''
  try {
    const target = parseAddress(address, httpsPort, endpoint.port)
    const canonical = invitationAddress(target)
    if (localAddress(parseAddress(canonical).host)) {
      problem = 'Enter the server address your guest can reach.'
    } else {
      link = invitationLink(target, code, identity, endpoint)
      serverAddress = canonical
    }
  } catch (error) {
    problem = error instanceof Error ? error.message : 'Check the server address.'
  }
  const web = link.startsWith('https://')
  const install = installationStep(link, invite.installRevision)
  const expires = invite.expiresAt == null ? '' : time.expiry.format(invite.expiresAt)
  // The server name is untrusted display text. Keep a second URL or line
  // from masquerading as the host's private invitation.
  const label = server.label.replace(/[\r\n]+/g, ' ').replaceAll('://', ': //')
  const title = `Join ${label} on Sideband`
  const invitation = [
    title,
    ...(install ? ['', install.instruction, ...(install.url ? [install.url] : []), ''] : []),
    invitationInstruction,
    '',
    link,
    '',
    'Server: ' + serverAddress,
    ...(expires ? ['Expires: ' + expires] : []),
  ].join('\n')

  function clearStatus() {
    attempt.current++
    setStatus(undefined)
  }
  async function copy(kind: CopyKind) {
    if (!link) return
    const id = ++attempt.current
    try {
      await navigator.clipboard.writeText(kind === 'link' ? link : invitation)
      if (id === attempt.current) setStatus({ kind, manual: false })
    } catch {
      if (id === attempt.current) setStatus({ kind, manual: true })
    }
  }
  const copied = status && !status.manual
  const feedback = copied
    ? status.kind === 'invitation'
      ? web
        ? 'Invitation copied. Your friend can paste the entire message into Sideband.'
        : 'Invitation copied. Send the whole message to your friend.'
      : web
        ? 'Web link copied. Your friend can open it in a browser.'
        : 'Link copied. Your friend can open it in Sideband.'
    : web
      ? 'This link opens a web page where your friend can launch Sideband.'
      : install?.url
        ? 'Copy invitation includes an install link. Copy link opens the app directly.'
        : 'Copy invitation tells your friend to ask you for the installer.'

  return (
    <section className="invitation-result" aria-labelledby="invitation-heading">
      <h2 ref={heading} tabIndex={-1} id="invitation-heading">
        Your invitation
      </h2>
      <p>Share it privately. You can only copy this invitation while this window is open.</p>
      <div className="invitation-preview">
        {status?.manual ? (
          <>
            <h3>Copy the {status.kind} manually</h3>
            <label>
              Clipboard access is unavailable. Select the {status.kind} and use Copy.
              <textarea
                readOnly
                ref={manual}
                value={status.kind === 'link' ? link : invitation}
                onFocus={(e) => e.target.select()}
                rows={status.kind === 'link' ? 2 : 5}
              />
            </label>
          </>
        ) : (
          <>
            <h3>{title}</h3>
            <p>
              {install && (
                <>
                  {install.instruction}
                  <br />
                </>
              )}
              {invitationInstruction}
            </p>
            <details open={editing} onToggle={(event) => setEditing(event.currentTarget.open)}>
              <summary title="Shared server address">
                <span>Server</span>
                <strong>{serverAddress || 'Enter a shared address'}</strong>
              </summary>
              <label>
                Address your guest can reach
                <input
                  value={address}
                  placeholder={
                    endpoint.port === DEFAULT_PORT
                      ? 'friends.example'
                      : `friends.example:${endpoint.port}`
                  }
                  onChange={(e) => {
                    setAddress(e.target.value)
                    clearStatus()
                  }}
                />
              </label>
              {endpoint.port !== DEFAULT_PORT && (
                <p>Uses port {endpoint.port} unless you enter another.</p>
              )}
              <label>
                HTTPS port (if different)
                <input
                  value={httpsPort}
                  inputMode="numeric"
                  onChange={(e) => {
                    setHttpsPort(e.target.value)
                    clearStatus()
                  }}
                />
              </label>
              {problem && (
                <p role="alert">
                  {address
                    ? problem
                    : 'This connection uses a local address. Enter the address your guest uses to reach this server.'}
                </p>
              )}
            </details>
            {expires && (
              <div className="invitation-expiry">
                <span>Expires</span>
                <strong>{expires}</strong>
              </div>
            )}
          </>
        )}
      </div>
      <div className="invitation-actions">
        <button className="button primary" disabled={!link} onClick={() => void copy('link')}>
          Copy link
        </button>
        <button
          className="button secondary"
          disabled={!link}
          onClick={() => void copy('invitation')}
        >
          Copy invitation
        </button>
        <button className="button secondary" onClick={done}>
          Back to invites
        </button>
      </div>
      <p role="status" className={copied ? 'invitation-copied' : ''}>
        {link && feedback}
      </p>
    </section>
  )
}
