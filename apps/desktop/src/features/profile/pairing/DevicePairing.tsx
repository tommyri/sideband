import { useCallback, useEffect, useRef, useState } from 'react'
import { Check, Clock, Link, Monitor, ShieldCheck } from 'lucide-react'
import type { PairView } from '../../../lib/generated/PairView'
import { friendlyError } from '../../onboarding/validation'
import { SyncSetup } from './SyncSetup'
import {
  startPairing,
  joinPairing,
  updatePairing,
  pairingLink,
  readInvitation,
  relayAddress,
} from './api'
import type { LocalProfile } from '../../../lib/generated/LocalProfile'
import './pairing.css'

type Props = {
  profile?: LocalProfile
  invitation?: string
  onInstalling: (busy: boolean) => void
  onLinked: (name: string, device: string) => void
  onBackup: () => void
  onHome: () => void
  onClose: () => void
}

function invitationAddress(input: string) {
  try {
    const { target, code } = readInvitation(input, '')
    return code ? relayAddress(target) : ''
  } catch {
    return ''
  }
}
const defaultDevice = () =>
  /Windows/i.test(navigator.userAgent)
    ? 'Windows PC'
    : /Mac/i.test(navigator.userAgent)
      ? 'Mac'
      : 'Desktop computer'

function Lifetime() {
  const [left, setLeft] = useState(300)
  useEffect(() => {
    const end = Date.now() + 300000
    const timer = setInterval(
      () => setLeft(Math.max(0, Math.ceil((end - Date.now()) / 1000))),
      1000,
    )
    return () => clearInterval(timer)
  }, [])
  return (
    <span className="pair-timer">
      <Clock size={16} />
      {left
        ? 'Expires in ' + Math.floor(left / 60) + ':' + String(left % 60).padStart(2, '0')
        : 'Code expired'}
    </span>
  )
}

export function DevicePairing({
  profile,
  invitation = '',
  onInstalling,
  onLinked,
  onClose,
  onBackup,
  onHome,
}: Props) {
  const source = !!profile
  const profileId = profile?.id
  const [view, setView] = useState<PairView | null>(null)
  const [input, setInput] = useState(invitation)
  const [code, setCode] = useState('')
  const [name, setName] = useState(defaultDevice)
  const [pending, setPending] = useState(false)
  const [error, setError] = useState('')
  const [approvedDevice, setApprovedDevice] = useState('')
  const deviceField = useRef<HTMLInputElement>(null)
  const addressField = useRef<HTMLInputElement>(null)
  const focusNext = useRef<typeof deviceField | null>(null)
  useEffect(() => {
    if (pending || !focusNext.current) return
    focusNext.current.current?.focus()
    focusNext.current = null
  })
  const [matched, setMatched] = useState(false)
  const [copied, setCopied] = useState(false)
  const [entry, setEntry] = useState<'guide' | 'link' | 'manual'>(invitation ? 'link' : 'guide')
  const [problem, setProblem] = useState<'duplicate' | 'expired' | 'invalid'>()
  const session = useRef('')
  const mounted = useRef(true)
  const kind = view?.kind
  const phrase = view?.kind === 'review' ? view.phrase : undefined
  const manual = entry === 'manual'
  const address = !manual && invitationAddress(input)
  const changeEntry = (next: typeof entry) => {
    setInput('')
    setCode('')
    setError('')
    setProblem(undefined)
    if (next !== 'guide') focusNext.current = addressField
    setEntry(next)
    setView(null)
  }
  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
      const id = session.current
      session.current = ''
      if (id) void updatePairing(id, 'cancel').catch(() => {})
    }
  }, [])

  const fail = useCallback((e: unknown) => {
    setError(friendlyError(e))
    const code = (e as { code?: string })?.code
    if (code === 'pair_device') focusNext.current = deviceField
    if (code === 'profile_exists') setProblem('duplicate')
    if (code === 'pair_ended') setProblem('expired')
    if (code === 'pair_changed' || code === 'pair_invalid') setProblem('invalid')
    if (['profile_exists', 'pair_invalid', 'pair_ended', 'pair_changed'].includes(code ?? '')) {
      const id = session.current
      session.current = ''
      if (id) void updatePairing(id, 'cancel').catch(() => {})
      setView(null)
      setMatched(false)
    }
  }, [])
  useEffect(() => {
    if (kind !== 'invite') return
    const timer = setTimeout(() => fail({ code: 'pair_ended' }), 300_000)
    return () => clearTimeout(timer)
  }, [kind, fail])
  useEffect(() => {
    if (!['invite', 'compare', 'review'].includes(kind ?? '') || pending) return
    const id = session.current
    let active = true
    let timeout: ReturnType<typeof setTimeout>
    async function poll() {
      try {
        const result = await updatePairing(id, 'check')
        if (!active || session.current !== id) return
        setError('')
        if (result.kind !== 'waiting') {
          if (result.kind === 'review' && result.phrase !== phrase) setMatched(false)
          setView(result)
        }
      } catch (e) {
        if (!active || session.current !== id) return
        fail(e)
      }
      if (active && session.current === id) timeout = setTimeout(() => void poll(), 1500)
    }
    timeout = setTimeout(() => void poll(), 800)
    return () => {
      active = false
      clearTimeout(timeout)
    }
  }, [kind, pending, fail, phrase])

  async function begin() {
    const id = crypto.randomUUID()
    session.current = id
    setPending(true)
    setError('')
    setMatched(false)
    setCopied(false)
    try {
      let result: PairView
      if (source) {
        result = await startPairing(id, profileId)
      } else {
        let details
        try {
          details = readInvitation(input, code)
        } catch (e) {
          focusNext.current = addressField
          throw e
        }
        result = await joinPairing(id, details.target, details.code, name.trim())
      }
      if (!mounted.current || session.current !== id) {
        void updatePairing(id, 'cancel').catch(() => {})
        return
      }
      setView(result)
    } catch (e) {
      if (mounted.current && session.current === id) {
        session.current = ''
        setView(null)
        fail(e)
      }
    } finally {
      if (mounted.current && (!session.current || session.current === id)) setPending(false)
    }
  }
  async function act(action: 'install' | 'approve' | 'cancel') {
    const id = session.current
    if (!id) return
    if (action !== 'cancel') onInstalling(true)
    setPending(true)
    setError('')
    try {
      const next = await updatePairing(id, action)

      if (!mounted.current || session.current !== id) return
      session.current = ''
      if (next.kind === 'allowed' && view?.kind === 'review') setApprovedDevice(view.device)
      if (next.kind === 'linked') onLinked(next.name, name.trim())
      else setView(next)
    } catch (e) {
      if (mounted.current) fail(e)
    } finally {
      if (mounted.current) {
        setPending(false)
        if (action !== 'cancel') onInstalling(false)
      }
    }
  }
  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text)
      setCopied(true)
      setError('')
    } catch {
      setError('Couldn’t copy the link. Enter the server address and one-time code instead.')
    }
  }
  if (problem === 'duplicate') return <ExistingProfile onHome={onHome} />
  if (problem || kind === 'closed')
    return (
      <>
        <h2>{problem === 'expired' ? 'This request ended or expired' : 'Pairing stopped'}</h2>
        <p>
          {problem === 'invalid'
            ? error
            : source
              ? 'Make a new link and code to try again.'
              : 'Get a new link or code from your other computer.'}
        </p>
        <div className="pair-actions">
          <button className="button primary" onClick={() => changeEntry('link')}>
            {source ? 'Create new link and code' : 'Try again'}
          </button>
          <button className="button secondary" onClick={onClose}>
            {source ? 'Done' : 'Back'}
          </button>
        </div>
      </>
    )
  if (!view && !source && entry === 'guide')
    return (
      <>
        <h2>Use your profile on this computer</h2>
        <p>
          You’ll keep your usernames, roles and servers. Have both computers nearby so you can check
          that they’re connecting to each other.
        </p>
        <ol className="pair-guide">
          <li>On your other computer, open Settings → Profile and devices.</li>
          <li>Choose Manage next to the profile you want to bring over.</li>
          <li>Select Add another computer. Keep that window open.</li>
        </ol>
        <div className="pair-actions">
          <button className="button primary" onClick={() => changeEntry('link')}>
            I have a link or code
          </button>
          <button className="button secondary" onClick={onClose}>
            Back
          </button>
        </div>
        <p className="pair-note">
          Can’t use the other computer?{' '}
          <button className="pair-link" onClick={onBackup}>
            Restore from backup
          </button>
        </p>
      </>
    )

  const canContinue = !!name.trim() && (manual ? !!input.trim() && !!code.trim() : !!address)
  return (
    <>
      {!view &&
        (profile ? (
          <SyncSetup
            profileId={profile.id}
            start={begin}
            pending={pending}
            failed={!!error}
            clearError={() => setError('')}
            backup={onBackup}
            cancel={onClose}
          />
        ) : (
          <form
            onSubmit={(e) => {
              e.preventDefault()
              if (canContinue && !pending) void begin()
            }}
          >
            <h2>{manual ? 'Enter the address and code' : 'Use your private link'}</h2>
            <p>
              {manual
                ? 'Copy both details from your other computer. The code works once.'
                : 'Paste the link from Add another computer on your other device.'}
            </p>
            <fieldset disabled={pending} className="pair-fields">
              {manual ? (
                <div className="pair-manual">
                  <label>
                    Server address
                    <input
                      ref={addressField}
                      value={input}
                      autoComplete="off"
                      spellCheck={false}
                      placeholder="Server address from the other screen"
                      onChange={(e) => setInput(e.target.value)}
                    />
                  </label>
                  <label>
                    One-time code
                    <input
                      value={code}
                      spellCheck={false}
                      autoComplete="off"
                      placeholder="XXXXX-XXXXX-XXXXX"
                      onChange={(e) => setCode(e.target.value)}
                    />
                  </label>
                </div>
              ) : address ? (
                <div className="pair-row">
                  <Link size={18} />
                  <div>
                    <strong>Link received</strong>
                    <small>{address}</small>
                  </div>
                  <button
                    type="button"
                    className="button secondary"
                    onClick={() => changeEntry('link')}
                  >
                    Change
                  </button>
                </div>
              ) : (
                <>
                  <label>
                    Private link
                    <input
                      ref={addressField}
                      value={input}
                      spellCheck={false}
                      autoComplete="off"
                      placeholder="Paste the link here"
                      onChange={(e) => {
                        setInput(e.target.value)
                        if (invitationAddress(e.target.value)) focusNext.current = deviceField
                      }}
                    />
                  </label>
                  {input.trim() && (
                    <small role="alert">
                      Paste the full private link or enter the address and code instead.
                    </small>
                  )}
                </>
              )}
              {!address && (
                <button
                  className="pair-link"
                  type="button"
                  onClick={() => changeEntry(manual ? 'link' : 'manual')}
                >
                  {manual ? 'Use a private link instead' : 'Enter an address and code instead'}
                </button>
              )}
              <label>
                Name this computer
                <input
                  ref={deviceField}
                  value={name}
                  maxLength={64}
                  required
                  onChange={(e) => setName(e.target.value)}
                />
              </label>
              <small>You’ll see this name when you approve access.</small>
            </fieldset>
            <div className="pair-actions">
              <button className="button primary" disabled={!canContinue || pending}>
                {pending ? 'Requesting access…' : 'Continue'}
              </button>
              <button type="button" className="button secondary" onClick={onClose}>
                Cancel
              </button>
            </div>
          </form>
        ))}
      {view?.kind === 'invite' && (
        <>
          <h2>Add another computer</h2>
          <p>
            On the new computer, select I have a link or code. Send yourself a private link or enter
            the two details below on that computer.
          </p>
          <div className="pair-actions">
            <button
              className="button primary"
              onClick={() => void copy(pairingLink(view.target, view.code))}
            >
              {copied ? 'Link copied' : 'Copy private link'}
            </button>
            <Lifetime />
          </div>
          <dl className="pair-details">
            <dt>Server address</dt>
            <dd>{relayAddress(view.target)}</dd>
            <dt>One-time code</dt>
            <dd>{view.code}</dd>
          </dl>
          <p className="pair-note">
            <ShieldCheck size={18} />
            Keep this window open. You’ll approve the request here.
          </p>
          <button
            className="button secondary"
            disabled={pending}
            onClick={() => void act('cancel')}
          >
            Cancel pairing
          </button>
        </>
      )}
      {(view?.kind === 'compare' || view?.kind === 'review') && (
        <>
          <h2>{source ? 'Allow ' + view.device + '?' : 'Check the three words'}</h2>
          <p>
            {view.kind === 'review' ? (
              <>
                {view.device} will get access to {profile?.name}’s {view.memberships} server{' '}
                {view.memberships === 1 ? 'account' : 'accounts'}
                {profile?.memberships.length === view.memberships &&
                view.memberships > 0 &&
                view.memberships <= 2
                  ? ' on ' + profile.memberships.map((m) => m.name).join(' and ')
                  : ''}
                . Only allow the computer you’re setting up.
              </>
            ) : (
              'Compare these words with the ones on your other computer. If they differ, cancel the request.'
            )}
          </p>
          <div className="pair-phrase">
            <ShieldCheck size={18} />
            <div>
              Check on both computers<strong>{view.phrase}</strong>
            </div>
          </div>
          {source ? (
            <>
              <label className="pair-match">
                <input
                  type="checkbox"
                  checked={matched}
                  disabled={pending}
                  onChange={(e) => setMatched(e.target.checked)}
                />
                The three words match on both computers
              </label>
              <div className="pair-actions">
                <button
                  className="button primary"
                  disabled={!matched || pending}
                  onClick={() => void act('approve')}
                >
                  Allow {view.device}
                </button>
                <button
                  className="button secondary"
                  disabled={pending}
                  onClick={() => void act('cancel')}
                >
                  Deny request
                </button>
              </div>
              <p className="pair-note">
                Deny the request if the words differ or you don’t recognize this computer.
              </p>
            </>
          ) : (
            <>
              <p className="pair-note" role="status">
                Waiting for approval on your other computer…
              </p>
              <button
                className="button secondary"
                disabled={pending}
                onClick={() => void act('cancel')}
              >
                Cancel pairing
              </button>
            </>
          )}
        </>
      )}
      {kind === 'allowed' && (
        <>
          <h2>Access approved</h2>
          <p>
            On {approvedDevice}, choose Finish setup before the link expires. You can keep using
            Sideband here.
          </p>
          <p className="pair-approved">
            <Check size={18} /> Approved for {approvedDevice}
          </p>
          <button className="button primary" onClick={onClose}>
            Done
          </button>
        </>
      )}
      {kind === 'ready' && (
        <>
          <h2>Your other computer approved</h2>
          <p>
            Finish setup to add your profile and its server accounts to {name.trim()}. Any profiles
            already here will stay on this computer.
          </p>
          <div className="pair-device">
            <Monitor size={20} />
            <div>
              <strong>{name.trim()}</strong>
              <small>Microphone, push-to-talk and notification settings stay local.</small>
            </div>
          </div>
          <div className="pair-actions">
            <button
              className="button primary"
              disabled={pending}
              onClick={() => void act('install')}
            >
              {pending ? 'Finishing…' : 'Finish setup'}
            </button>
            <button
              className="button secondary"
              disabled={pending}
              onClick={() => void act('cancel')}
            >
              Cancel
            </button>
          </div>
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </>
  )
}

export function ExistingProfile({ onHome }: { onHome: () => void }) {
  return (
    <>
      <h2>This profile is already here</h2>
      <p>Choose the existing profile when you connect. Your other profiles haven’t changed.</p>
      <button className="button primary" onClick={onHome}>
        Show my servers
      </button>
    </>
  )
}
