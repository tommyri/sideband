import {
  useEffect,
  useEffectEvent,
  useRef,
  useState,
  type ClipboardEvent,
  type FormEvent,
} from 'react'
import { useStore } from 'zustand'
import { accessFailure, createJoinFlow, recoveryIntent } from './joinFlow'
import { ChevronRight, X } from 'lucide-react'
import { approveFingerprint, connect, probeServer, enablePublicCertificate } from '../../lib/api'
import type { ApiError, ProbeInput, ServerSummary } from '../../lib/bindings'
import { useAppStore } from '../../store/app-store'
import {
  accountErrors,
  friendlyError,
  groupedFingerprint,
  InvalidHttpsPort,
  parseAddress,
  parseServerInvitation,
  usernameTypingIssue,
  type AccountField,
} from './validation'
import { ServerIdentity } from '../../components/ServerIdentity'
import { usePairingLink } from '../profile/pairing/usePairingLink'
import { ProfileSettings } from '../profile/ProfileSettings'
import { ProfileImage } from '../profile/ProfileImage'
import { useProfileDetails } from '../profile/details'
import './onboarding.css'
import { createLocalProfile, getLocalProfile, suggestedUsername } from './localProfile'
import { getServerProfiles } from './server-profile-api'
import { ProfileRows } from './ServerProfiles'
import type { ProfileChoices } from '../../lib/generated/ProfileChoices'
import type { ProfileChoice } from '../../lib/generated/ProfileChoice'
import { isTauri } from '../../lib/tauri'
import { reconnect } from './reconnect'
import { serverName } from '../../lib/serverName'

type Field = AccountField | 'address' | 'httpsPort' | 'compared' | 'profileName'
type FieldErrors = Partial<Record<Field, string>>

function matchesServer(server: ServerSummary, input: ProbeInput) {
  return server.host.toLowerCase() === input.host && server.port === input.port
}

function JoinField({
  name,
  label,
  value,
  onChange,
  onPaste,
  hint,
  placeholder,
  issue,
  disabled,
  required = name !== 'httpsPort',
  autoComplete = 'off',
}: {
  name: Exclude<Field, 'compared'>
  label: string
  value: string
  onChange: (value: string) => void
  onPaste?: (event: ClipboardEvent<HTMLInputElement>) => void
  hint?: string
  placeholder?: string
  issue?: string
  disabled: boolean
  required?: boolean
  autoComplete?: string
}) {
  return (
    <div className="join-field">
      <label htmlFor={`join-${name}`}>{label}</label>
      <input
        id={`join-${name}`}
        name={name}
        type="text"
        value={value}
        disabled={disabled}
        required={required}
        inputMode={name === 'httpsPort' ? 'numeric' : undefined}
        spellCheck={false}
        autoCapitalize="none"
        autoComplete={autoComplete}
        aria-invalid={!!issue}
        aria-describedby={issue || hint ? `join-${name}-hint` : undefined}
        placeholder={placeholder}
        onPaste={onPaste}
        onChange={(e) => onChange(e.target.value)}
      />
      {(issue || hint) && (
        <p
          id={`join-${name}-hint`}
          className={issue ? 'join-error' : undefined}
          role={issue ? 'alert' : undefined}
        >
          {issue || hint}
        </p>
      )}
    </div>
  )
}

export function ConnectDialog() {
  const open = useAppStore((s) => s.connectOpen)
  const server = useAppStore((s) => s.connectServer)
  const { link, clear } = usePairingLink()
  if (link)
    return (
      <ProfileSettings
        key={link}
        initialSection="join"
        invitation={link}
        close={clear}
        onRestored={() => {
          clear()
          useAppStore.getState().setConnectOpen(false)
        }}
      />
    )
  return open ? <Onboarding key={server?.id ?? ''} server={server} /> : null
}

function Onboarding({ server }: { server: ServerSummary | null }) {
  const close = useAppStore((s) => s.setConnectOpen)
  const servers = useAppStore((s) => s.servers)
  const firstServer = servers.length === 0
  const add = useAppStore((s) => s.addConnection)
  const dialog = useRef<HTMLDialogElement>(null)
  const [address, setAddress] = useState(
    server ? `${server.host.includes(':') ? `[${server.host}]` : server.host}:${server.port}` : '',
  )
  const [httpsPort, setHttpsPort] = useState(
    server && server.httpsPort !== server.port ? String(server.httpsPort) : '',
  )
  const [flow] = useState(() => createJoinFlow(server, useAppStore.getState().pickerIntent))
  const {
    step,
    guide,
    operation,
    destination,
    profileError,
    selected,
    remember,
    recovery,
    alternative,
    failedId,
    failureName,
    localProfile: storedName,
  } = useStore(flow.state)
  const { target, probe, choices } = destination ?? {}
  const localProfile = selected?.name ?? storedName
  const [haveProfile, setHaveProfile] = useState(false)
  const alternatives = choices?.profiles.filter((p) => p.id !== failedId && p.username)
  const profile = useProfileDetails((s) => s.profile)
  const [profileName, setProfileName] = useState('')
  const active = operation?.kind
  const profileEntry =
    active === 'join' || active === 'restore' || active === 'backup' ? active : null
  const checking =
    active === 'discover' ||
    active === 'domain' ||
    active === 'choices' ||
    (active === 'read' && !!server && !destination)
  const pending =
    !!active &&
    !profileEntry &&
    active !== 'discover' &&
    active !== 'read' &&
    !(active === 'choices' && step === 'address')
  const [retryDomain, setRetryDomain] = useState(false)
  const [error, setError] = useState('')
  const [errors, setErrors] = useState<FieldErrors>({})
  const [advanced, setAdvanced] = useState(false)
  const [compared, setCompared] = useState(false)
  const [enteredUsername, setUsername] = useState<string | null>(null)
  const [invite, setInvite] = useState('')
  const pastedInvitation = useRef(false)
  const retryConnection = useRef(useAppStore.getState().reconnectAfterTrust)
  const canRegister = probe?.registrationMode === 'invite' || probe?.registrationMode === 'open'
  const changedPin = !!probe?.previousFingerprint && probe.previousFingerprint !== probe.fingerprint
  const savedServer = target && servers.find((s) => matchesServer(s, target))
  const knownUsername = selected ? selected.username : choices ? null : savedServer?.profileUsername
  const profileCapable = probe?.capabilities?.includes('profileSignIn') === true
  const loadingProfile = !server && localProfile === undefined && !profileError
  const picking = step === 'auth' && !!choices?.profiles.length && !selected && !recovery
  const recovering = step === 'auth' && !!recovery
  const returningProfile = !!knownUsername || !canRegister
  const needsInvite = !returningProfile && probe?.registrationMode === 'invite'
  const unsupported = step === 'auth' && !profileCapable
  const username = knownUsername ?? enteredUsername ?? suggestedUsername(localProfile)
  // Derived from the value: the form clears stored field errors on every edit.
  const usernameTypingError = returningProfile ? undefined : usernameTypingIssue(username)
  // Certificate review and a saved session's reconnect work without a profile.
  const unsupportedPlatform = profileError?.code === 'profile_unsupported'
  const profileBlocked = !!profileError && step !== 'trust' && !(step === 'address' && !!server)
  const showForm = !profileBlocked && !loadingProfile
  // The first profile is not optional: this step cannot be dismissed.
  const required = step === 'profile' && localProfile === null && !profileEntry
  const invalidFocus = useRef<Field | undefined>(undefined)
  const form = useRef<HTMLFormElement>(null)

  function readProfile(onOpen = false) {
    function resume() {
      if (server && onOpen) findServer()
    }
    void flow.run(
      'read',
      getLocalProfile,
      (name) => {
        flow.send({ type: 'profileRead', name, saved: !!server })
        resume()
      },
      (failure) => {
        flow.send({ type: 'blocked', failure })
        resume()
      },
    )
  }
  const readProfileOnOpen = useEffectEvent(() => readProfile(true))
  useEffect(() => {
    readProfileOnOpen()
    const previous = document.activeElement as HTMLElement | null
    const modal = dialog.current
    modal?.showModal()
    return () => {
      flow.cancel()
      modal?.close()
      if (previous?.isConnected && previous !== document.body) previous.focus()
      else if (server && useAppStore.getState().selectedServerId === server.id)
        document.querySelector<HTMLButtonElement>('.saved-server-actions .primary')?.focus()
      else if (!useAppStore.getState().servers.length)
        document.querySelector<HTMLButtonElement>('.add-server')?.focus()
    }
  }, [server, flow])

  function focusField(name: Field) {
    const input = form.current?.elements.namedItem(name)
    if (input instanceof HTMLInputElement) input.focus()
  }
  useEffect(() => {
    if (step === 'trust' || (step === 'address' && server))
      dialog.current?.querySelector<HTMLElement>('h2')?.focus()
    else if (
      profileBlocked ||
      unsupported ||
      picking ||
      recovering ||
      (step === 'profile' && guide !== 'name') ||
      (step === 'auth' && (!localProfile || returningProfile))
    )
      dialog.current?.querySelector<HTMLElement>('h2')?.focus()
    else
      focusField(step === 'address' ? 'address' : step === 'profile' ? 'profileName' : 'username')
  }, [
    step,
    localProfile,
    returningProfile,
    server,
    picking,
    recovering,
    profileBlocked,
    guide,
    unsupported,
  ])
  // After a native request, wait until the inputs are enabled again before focusing the error.
  useEffect(() => {
    if (invalidFocus.current && !pending) {
      focusField(invalidFocus.current)
      invalidFocus.current = undefined
    }
  }, [errors, pending])

  function reportErrors(issues: FieldErrors) {
    invalidFocus.current = Object.keys(issues)[0] as Field | undefined
    setErrors(issues)
  }
  function editAddress(value: string, https = false) {
    flow.cancel()
    setRetryDomain(false)
    setError('')
    setErrors({})
    if (https) {
      setHttpsPort(value)
      return
    }
    setAddress(value)
    if (pastedInvitation.current) setHttpsPort('')
    pastedInvitation.current = false
    setInvite('')
  }
  function pasteAddress(event: ClipboardEvent<HTMLInputElement>) {
    const text = event.clipboardData.getData('text/plain').trim()
    // Let the input handle ordinary address pastes (including selection replacement).
    if (!/[\r\n]/.test(text)) return
    // A single-line input would strip the field boundaries from the host's message.
    event.preventDefault()
    try {
      const invitation = parseServerInvitation(text)
      editAddress(invitation.address)
      setHttpsPort(invitation.httpsPort)
      setInvite(invitation.code)
      pastedInvitation.current = true
    } catch (error) {
      editAddress('')
      setHttpsPort('')
      reportErrors({ address: friendlyError(error) })
    }
  }
  function refreshChoices(target: ProbeInput, done: (list: ProfileChoices) => void) {
    void flow.run(
      'choices',
      () => getServerProfiles(target),
      done,
      (e) => setError(friendlyError(e)),
    )
  }
  function continueSignIn() {
    flow.send({ type: 'approved' })
    if (!server || !retryConnection.current) return
    if (server.profileUsername && flow.state.getState().profileError) return
    void flow.run(
      'reconnect',
      () => reconnect(server),
      (result) => {
        useAppStore.getState().applyReconnectResult(result)
        close(false)
      },
      (e) => {
        const failure = e as Partial<ApiError> | null
        retryConnection.current = !!failure?.fingerprint
        if (failure?.fingerprint) {
          changeServer()
          setError(friendlyError(e))
        } else if (accessFailure(failure?.code)) {
          flow.send({ type: 'blocked', failure })
        } else if (server.profileSelection) {
          refreshChoices(server, (choices) => {
            flow.send({ type: 'refresh', choices })
            const reason = recoveryIntent(failure?.code)
            if (reason && reason !== 'pick') flow.send({ type: 'recover', reason })
            else setError(friendlyError(e))
          })
        } else setError(friendlyError(e))
      },
    )
  }
  function findServer(domain = false) {
    if (flow.state.getState().operation) return
    setError('')
    setErrors({})
    let input: ProbeInput
    try {
      input = parseAddress(address, httpsPort)
    } catch (e) {
      const field = e instanceof InvalidHttpsPort ? 'httpsPort' : 'address'
      if (field === 'httpsPort') setAdvanced(true)
      reportErrors({
        [field]: address.trim()
          ? friendlyError(e)
          : 'Enter a server address or paste an invitation.',
      })
      return
    }
    // Only the address and ports may cross the discovery boundary.
    void flow.run(
      domain ? 'domain' : 'discover',
      () => (domain ? enablePublicCertificate(input) : probeServer(input)),
      (found) => {
        const proceed = (list?: ProfileChoices) => {
          setRetryDomain(false)
          setCompared(false)
          flow.send({ type: 'found', destination: { target: input, probe: found, choices: list } })
          if (found.trusted) continueSignIn()
        }
        if (found.capabilities?.includes('profileSignIn') && isTauri()) {
          refreshChoices(input, proceed)
        } else proceed()
      },
      (e) => {
        setRetryDomain(domain)
        setError(friendlyError(e))
      },
    )
  }
  function trust() {
    if (!probe || !target) return
    if (!compared) {
      reportErrors({ compared: 'Compare the fingerprint with your host before continuing.' })
      return
    }
    setError('')
    void flow.run(
      'trust',
      () =>
        approveFingerprint({
          host: target.host,
          port: target.port,
          fingerprint: probe.fingerprint,
        }),
      continueSignIn,
      (e) => setError(friendlyError(e)),
    )
  }
  function openProfileSetup() {
    setError('')
    setErrors({})
    flow.send({ type: 'setup', guide: 'welcome' })
  }
  function saveProfile() {
    const name = profileName.trim()
    if (!name || [...name].length > 64) {
      reportErrors({ profileName: 'Choose a profile name between 1 and 64 characters.' })
      return
    }
    setError('')
    void flow.run(
      'create',
      () => createLocalProfile(name),
      (created) => {
        const ready = (list?: ProfileChoices) =>
          flow.send({ type: 'created', name: created, choices: list })
        if (target && choices) refreshChoices(target, ready)
        else ready()
      },
      (e) => setError(friendlyError(e)),
    )
  }
  function continueAfterProfile() {
    if (!target && useAppStore.getState().servers.length) close(false)
    else flow.send({ type: 'continue' })
  }
  function join(member?: ProfileChoice) {
    if (!target || !probe || unsupported || flow.state.getState().operation) return
    if (!localProfile && !member) {
      openProfileSetup()
      return
    }
    const chosen = member ?? selected
    const returning = !!member || returningProfile
    const invalid = returning ? {} : accountErrors(username, false, invite, probe.name)
    reportErrors(invalid)
    if (Object.keys(invalid).length) return
    setError('')
    void flow.run(
      'connect',
      () =>
        connect({
          ...target,
          ...(chosen
            ? {
                profileId: chosen.id,
                ...(remember && choices ? { rememberRevision: choices.revision } : {}),
              }
            : {}),
          username: returning ? '' : username.trim(),
          mode: member || knownUsername ? 'linkedProfile' : 'profile',
          inviteCode: !returning && needsInvite ? invite.trim() : '',
        }),
      (result) => add(result, target),
      (e) => {
        const failure = e as Partial<ApiError> | null
        const reason = recoveryIntent(failure?.code)
        if (failure?.fingerprint) {
          changeServer()
          findServer()
        } else if (accessFailure(failure?.code)) {
          flow.send({ type: 'blocked', failure })
        } else if (member && reason && reason !== 'pick') {
          flow.send({ type: 'recover', reason, profile: member })
        } else if (reason === 'pick' && choices) {
          setError(friendlyError(e))
          flow.send({ type: 'remember', checked: false })
          refreshChoices(target, (list) => flow.send({ type: 'refresh', choices: list }))
        } else if (
          !returning &&
          needsInvite &&
          failure?.code === 'server_4' &&
          /invite/i.test(failure.message ?? '')
        ) {
          reportErrors({ invite: 'This invite was rejected. Ask your host for a new code.' })
        } else if (!returning && failure?.code === 'server_6') {
          reportErrors({ username: friendlyError(e) })
        } else if (failure?.code === 'server_1') {
          setError(
            'This server declined your profile. Check with the server admin. If your account there was deleted, remove this server and join again.',
          )
        } else setError(friendlyError(e))
      },
    )
  }
  function pick(profile: ProfileChoice) {
    if (!target || !choices || flow.state.getState().operation) return
    setError('')
    setUsername(null)
    if (profile.username) join(profile)
    else flow.send({ type: 'select', profile })
  }
  function changeServer() {
    flow.cancel()
    flow.send({ type: 'address' })
    setCompared(false)
    if (!pastedInvitation.current) setInvite('')
    setError('')
    setErrors({})
  }
  function submit(event: FormEvent) {
    event.preventDefault()
    if (flow.state.getState().operation || !showForm) return
    if (step === 'profile') {
      if (guide === 'welcome') flow.send({ type: 'setup', guide: 'name' })
      else if (guide === 'name') void saveProfile()
      else flow.begin('backup')
    } else if (step === 'address') void findServer(retryDomain)
    else if (step === 'trust') void trust()
    else if (!picking && !recovering && !profileBlocked) join()
  }

  const { title, description, action } = {
    profile: {
      welcome: {
        title: 'Welcome to Sideband',
        description:
          'Sideband signs you in with a profile, not a password. Set yours up in three short steps.',
        action: 'Get started',
      },
      name: {
        title: 'Name your profile',
        description:
          'This is your name on this computer. You pick a username on each server you join.',
        action: 'Continue',
      },
      safe: {
        title: 'Keep your profile safe',
        description:
          'Your profile lives on this computer. Save a backup so you can restore it if this computer is lost.',
        action: 'Save a backup',
      },
    }[guide],
    address: {
      title: server
        ? `Sign in to ${serverName(server)}`
        : firstServer
          ? 'Join your first server'
          : 'Add a server',
      description: server ? address : 'Paste your invitation or enter the address from your host.',
      action: retryDomain ? 'Retry domain validation' : error ? 'Try again' : 'Find server',
    },
    trust: {
      title: changedPin ? 'Server certificate changed' : 'Check the server fingerprint',
      description: changedPin
        ? 'The certificate differs from the one you trusted. This could be a server reinstall or someone intercepting your connection. Verify the new fingerprint with the owner before replacing it.'
        : `Ask the host of ${address.trim()} for this fingerprint through a conversation you already trust. No login details have been sent.`,
      action: changedPin ? 'Replace trusted certificate' : 'Trust this server',
    },
    auth: {
      title: `${localProfile && returningProfile ? 'Sign in to' : 'Join'} ${probe?.name}`,
      description: unsupported
        ? 'This server can’t sign you in with a Sideband profile yet. Ask its host to update the server.'
        : localProfile
          ? ''
          : 'Create a Sideband profile to join this server.',
      action: knownUsername
        ? `Connect as ${knownUsername}`
        : returningProfile
          ? 'Sign in with profile'
          : localProfile
            ? 'Join with profile'
            : 'Create a Sideband profile',
    },
  }[step]
  return (
    <dialog
      ref={dialog}
      className="join-server"
      data-first={firstServer || undefined}
      data-picker={picking || recovering || undefined}
      data-auth={
        step === 'auth' || (step === 'address' && (server || unsupportedPlatform))
          ? true
          : undefined
      }
      data-setup={step === 'profile' || undefined}
      aria-labelledby="connect-title"
      onCancel={(e) => {
        e.preventDefault()
        if (!pending && !required) close(false)
      }}
      onKeyDown={(e) => {
        if (e.key !== 'Tab' || (e.target as HTMLElement).closest('dialog') !== e.currentTarget)
          return
        // The picker opens on its heading. Start Tab at that position in the dialog.
        const selector = picking
          ? 'button,input,summary,#connect-title:focus'
          : 'button,input,summary'
        const controls = Array.from(e.currentTarget.querySelectorAll<HTMLElement>(selector)).filter(
          (el) =>
            !el.matches(':disabled') &&
            (el.tagName === 'SUMMARY' || !el.closest('details:not([open])')) &&
            el.getClientRects().length,
        )
        if (!controls.length) return
        const index = controls.indexOf(document.activeElement as HTMLElement)
        e.preventDefault()
        const next =
          index < 0
            ? e.shiftKey
              ? controls.length - 1
              : 0
            : (index + controls.length + (e.shiftKey ? -1 : 1)) % controls.length
        controls[next]?.focus()
      }}
    >
      {profileEntry && operation && (
        <ProfileSettings
          initialSection={profileEntry}
          close={() => {
            if (flow.finish(operation) && profileEntry === 'backup') continueAfterProfile()
          }}
          onRestored={(name) => {
            if (!flow.finish(operation)) return
            flow.send({ type: 'restored', name })
            if (useAppStore.getState().servers.length > 0) close(false)
          }}
        />
      )}
      <header className="join-header">
        <span className="join-brand">
          <img src="/brand/sideband-mark.svg" alt="" width="28" height="28" />
          Sideband
        </span>
        {step === 'profile' ? (
          <p className="join-progress">
            Step {guide === 'welcome' ? 1 : guide === 'name' ? 2 : 3} of 3
          </p>
        ) : (
          <ol aria-label="Joining a server">
            {['Server', 'Profile', 'Chat'].map((label, i) => (
              <li
                key={label}
                aria-current={
                  (step === 'auth' || unsupportedPlatform ? 1 : 0) === i ? 'step' : undefined
                }
              >
                {label}
              </li>
            ))}
          </ol>
        )}
        {!required && (
          <button
            type="button"
            className="join-close"
            aria-label="Close"
            disabled={pending}
            onClick={() => close(false)}
          >
            <X size={18} />
          </button>
        )}
      </header>
      <form
        ref={form}
        onSubmit={submit}
        noValidate
        onChange={(e) => {
          const input = e.target
          if (!(input instanceof HTMLInputElement)) return
          const field = input.name as Field
          if (errors[field]) setErrors((current) => ({ ...current, [field]: undefined }))
        }}
      >
        <div className="join-scroll" key={step}>
          <div className="join-content">
            {step === 'auth' && target && probe && (
              <ServerIdentity
                name={probe.name}
                target={target}
                hasPublicIcon={probe.hasPublicIcon}
              />
            )}
            {step === 'auth' && target && probe && (
              <p className="join-certificate">
                {probe?.publicCertificate
                  ? 'Verified domain certificate'
                  : 'Trusted server fingerprint'}
              </p>
            )}
            <h2 tabIndex={-1} id="connect-title" className={loadingProfile ? 'sr-only' : undefined}>
              {profileBlocked
                ? unsupportedPlatform
                  ? 'Profiles aren’t supported here'
                  : 'Sideband can’t open your profile'
                : recovering
                  ? recovery === 'missing'
                    ? 'Your default profile is unavailable'
                    : `${probe?.name} declined sign-in`
                  : picking
                    ? 'Choose a profile'
                    : title}
            </h2>
            {profileBlocked && (
              <>
                <p className="join-intro profile-access-error">{profileError?.message}</p>
                <div className="join-actions">
                  <button
                    type="button"
                    className="join-primary"
                    disabled={active === 'read'}
                    onClick={() => (unsupportedPlatform ? close(false) : readProfile())}
                  >
                    {unsupportedPlatform ? 'Close' : 'Try again'}
                  </button>
                </div>
              </>
            )}
            {loadingProfile && (
              <span className="sr-only" role="status">
                Opening your profile…
              </span>
            )}
            {showForm && picking && choices && (
              <>
                <p className="join-intro">
                  {alternative
                    ? 'Select a profile for this visit.'
                    : choices.conflict
                      ? `Your computers remembered different profiles for ${probe?.name}.`
                      : choices.profiles.some((p) => !p.username)
                        ? `Select the profile you want to use on ${probe?.name}.`
                        : 'Select the profile you want to connect with.'}
                </p>
                {!alternative && (
                  <label className="remember-profile">
                    <input
                      type="checkbox"
                      aria-labelledby="picker-remember-label"
                      aria-describedby="picker-remember-description"
                      checked={remember}
                      disabled={pending}
                      onChange={(e) => flow.send({ type: 'remember', checked: e.target.checked })}
                    />
                    <span id="picker-remember-label">Remember for this server</span>
                    <small id="picker-remember-description">
                      Use this profile on your paired devices the next time you connect.
                    </small>
                  </label>
                )}
                <ProfileRows
                  profiles={alternative ? (alternatives ?? []) : choices.profiles}
                  server={probe?.name ?? ''}
                  disabled={pending}
                  choose={(p) => pick(p)}
                />
                {alternative && (
                  <button
                    type="button"
                    className="join-link"
                    onClick={() => {
                      flow.send({ type: 'back' })
                    }}
                  >
                    Back
                  </button>
                )}
              </>
            )}
            {showForm && recovering && (
              <>
                <p className="join-intro">
                  {recovery === 'missing'
                    ? `This computer can’t open ${choices?.unavailableName ?? failureName ?? 'your remembered profile'}. Link that profile from another device, or choose another profile.`
                    : `The server declined @${failureName}. Check with the server admin${alternatives?.length ? ' or choose another profile' : ''}. If your account there was deleted, remove this server and join again.`}
                </p>
                <div className="join-actions">
                  {recovery === 'missing' && (
                    <button
                      type="button"
                      className="join-primary"
                      onClick={() => flow.begin('join')}
                    >
                      Link this computer
                    </button>
                  )}
                  {!!alternatives?.length && (
                    <button
                      type="button"
                      className={recovery === 'missing' ? 'join-link' : 'join-primary'}
                      onClick={() => {
                        flow.send({ type: 'alternatives' })
                      }}
                    >
                      Choose a profile
                    </button>
                  )}
                </div>
              </>
            )}
            {showForm && !picking && !recovering && description && (
              <p className="join-intro">{description}</p>
            )}
            {showForm &&
              step === 'auth' &&
              !picking &&
              !recovering &&
              !unsupported &&
              localProfile && (
                <div className="join-profile">
                  <ProfileImage
                    name={localProfile}
                    photo={
                      selected
                        ? selected.photo
                        : profile?.name === localProfile
                          ? profile.photo
                          : null
                    }
                  />
                  <div>
                    <strong>{localProfile}</strong>
                    <p>Your Sideband profile</p>
                  </div>
                </div>
              )}
            {showForm && step === 'profile' && guide === 'name' && (
              <JoinField
                name="profileName"
                label="Profile name"
                value={profileName}
                onChange={setProfileName}
                autoComplete="nickname"
                issue={errors.profileName}
                disabled={pending}
              />
            )}
            {showForm && step === 'address' && !server && (
              <>
                <JoinField
                  name="address"
                  label="Server address or invitation"
                  value={address}
                  onChange={editAddress}
                  onPaste={pasteAddress}
                  placeholder="voice.example.com"
                  issue={errors.address}
                  disabled={pending}
                />
                <details open={advanced} onToggle={(e) => setAdvanced(e.currentTarget.open)}>
                  <summary>
                    <ChevronRight size={16} />
                    Advanced connection options
                  </summary>
                  <JoinField
                    name="httpsPort"
                    label="HTTPS port"
                    value={httpsPort}
                    onChange={(v) => editAddress(v, true)}
                    placeholder="Same as server port"
                    hint="Change this only if your host gave you a separate HTTPS port."
                    issue={errors.httpsPort}
                    disabled={pending}
                  />
                  <p>
                    Domain validation accepts valid certificate renewals. Disconnect before
                    switching an existing fingerprint pin.
                  </p>
                  <button
                    type="button"
                    className="join-link"
                    disabled={pending || checking || !address.trim()}
                    onClick={() => void findServer(true)}
                  >
                    Use domain certificate validation
                  </button>
                </details>
              </>
            )}
            {showForm && step === 'trust' && probe && (
              <>
                {changedPin && (
                  <div className="join-fingerprint">
                    <strong>Previously trusted</strong>
                    <code>{groupedFingerprint(probe.previousFingerprint!)}</code>
                  </div>
                )}
                <div className="join-fingerprint">
                  <strong>Server fingerprint (SHA-256)</strong>
                  <code>{groupedFingerprint(probe.fingerprint)}</code>
                </div>
                <label className="join-compare">
                  <input
                    type="checkbox"
                    name="compared"
                    checked={compared}
                    disabled={pending}
                    aria-invalid={!!errors.compared}
                    aria-describedby={errors.compared ? 'compare-error' : undefined}
                    onChange={(e) => {
                      setCompared(e.target.checked)
                      setErrors({})
                    }}
                  />
                  I compared the fingerprint and it matches.
                </label>
                {errors.compared && (
                  <p id="compare-error" role="alert" className="join-error">
                    {errors.compared}
                  </p>
                )}
              </>
            )}
            {showForm &&
              step === 'auth' &&
              !picking &&
              !recovering &&
              !unsupported &&
              localProfile && (
                <>
                  {!returningProfile && (
                    <JoinField
                      name="username"
                      label={`Username on ${probe?.name ?? server?.label ?? 'this server'}`}
                      autoComplete="username"
                      value={username}
                      onChange={setUsername}
                      disabled={pending}
                      issue={errors.username ?? usernameTypingError}
                      hint="3–32 lowercase letters, digits, underscores or dots."
                    />
                  )}
                  {needsInvite && (
                    <JoinField
                      name="invite"
                      label="Invite code"
                      required={false}
                      value={invite}
                      onChange={setInvite}
                      disabled={pending}
                      issue={errors.invite}
                    />
                  )}
                </>
              )}
            {showForm && step === 'auth' && selected && !returningProfile && (
              <label className="remember-profile">
                <input
                  type="checkbox"
                  checked={remember}
                  disabled={pending}
                  onChange={(e) => flow.send({ type: 'remember', checked: e.target.checked })}
                />
                Remember for this server
              </label>
            )}
            {showForm && error && (
              <p role="alert" className="join-error">
                {error}
              </p>
            )}
            {showForm &&
              !picking &&
              !recovering &&
              !unsupported &&
              !(step === 'address' && server && !error) && (
                <div className="join-actions">
                  <button
                    className={
                      'join-primary' + (step === 'trust' && changedPin ? ' join-replace' : '')
                    }
                    type="submit"
                    disabled={checking || pending}
                  >
                    {checking ? 'Checking server…' : pending ? 'Please wait…' : action}
                  </button>
                  {step === 'profile' && guide === 'name' && (
                    <button
                      type="button"
                      className="join-link"
                      disabled={pending}
                      onClick={() => flow.send({ type: 'setup', guide: 'welcome' })}
                    >
                      Back
                    </button>
                  )}
                  {step === 'profile' && guide === 'safe' && (
                    <button
                      type="button"
                      className="join-link"
                      disabled={pending}
                      onClick={continueAfterProfile}
                    >
                      Later
                    </button>
                  )}
                  {step === 'profile' && guide === 'welcome' && !haveProfile && (
                    <button
                      type="button"
                      className="join-link"
                      disabled={pending}
                      onClick={() => setHaveProfile(true)}
                    >
                      I already have a profile
                    </button>
                  )}
                  {step === 'profile' && guide === 'welcome' && haveProfile && (
                    <>
                      <button
                        type="button"
                        className="join-link"
                        disabled={pending}
                        onClick={() => flow.begin('join')}
                      >
                        Link this computer
                      </button>
                      <button
                        type="button"
                        className="join-link"
                        disabled={pending}
                        onClick={() => flow.begin('restore')}
                      >
                        Restore from backup
                      </button>
                    </>
                  )}
                </div>
              )}
            {checking && (
              <span className={server ? 'join-checking' : 'sr-only'} role="status">
                Checking server…
              </span>
            )}
            {showForm &&
              step !== 'profile' &&
              (!server || !!selected) &&
              !(picking && alternative) &&
              !recovering &&
              (step === 'address' ? (
                <details className="join-help">
                  <summary>Where do I get an address?</summary>
                  <p>
                    Ask your host for a Sideband invitation and paste the whole message. It includes
                    the server address and invite code. If you have just the server address, enter
                    it here.
                  </p>
                </details>
              ) : (
                <button
                  className="join-link join-back"
                  type="button"
                  disabled={pending}
                  onClick={() => {
                    if (selected && choices) {
                      flow.send({ type: 'back' })
                      setUsername(null)
                      setErrors({})
                      setError('')
                    } else changeServer()
                  }}
                >
                  Back
                </button>
              ))}
          </div>
        </div>
      </form>
    </dialog>
  )
}
