import {
  useEffect,
  useEffectEvent,
  useRef,
  useState,
  type ClipboardEvent,
  type FormEvent,
} from 'react'
import { ChevronRight, X } from 'lucide-react'
import {
  approveFingerprint,
  connect,
  getSnapshot,
  probeServer,
  enablePublicCertificate,
} from '../../lib/api'
import type { ApiError, ProbeInput, ServerProbe, ServerSummary } from '../../lib/bindings'
import { useAppStore } from '../../store/app-store'
import {
  accountErrors,
  friendlyError,
  groupedFingerprint,
  InvalidHttpsPort,
  parseAddress,
  parseServerInvitation,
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
type JoinMode = 'profile' | 'login' | 'register'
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
        type={name === 'password' ? 'password' : 'text'}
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
  const [target, setTarget] = useState<ProbeInput | null>(null)
  const [probe, setProbe] = useState<ServerProbe | null>(null)
  const [step, setStep] = useState<'address' | 'trust' | 'auth' | 'profile'>('address')
  const [chosenMode, setMode] = useState<JoinMode | null>(null)
  const [localProfile, setLocalProfile] = useState<string | null>()
  const intent = useAppStore((s) => s.pickerIntent)
  const [choices, setChoices] = useState<ProfileChoices>()
  const [selected, setSelected] = useState<ProfileChoice>()
  const [remember, setRemember] = useState(false)
  const [recovery, setRecovery] = useState<'missing' | 'declined' | null>(
    intent === 'missing' || intent === 'declined' ? intent : null,
  )
  const [alternative, setAlternative] = useState<'missing' | 'declined' | null>(null)
  const [failedId, setFailedId] = useState(server?.profileSelection?.defaultId)
  const alternatives = choices?.profiles.filter((p) => p.id !== failedId && p.username)
  const [failureName, setFailureName] = useState(server?.profileUsername)
  const profile = useProfileDetails((s) => s.profile)
  const [profileName, setProfileName] = useState('')
  const [profileEntry, setProfileEntry] = useState<'restore' | 'join' | null>(null)
  const [checking, setChecking] = useState(false)
  const [retryDomain, setRetryDomain] = useState(false)
  const [pending, setPending] = useState(false)
  const [error, setError] = useState('')
  const [errors, setErrors] = useState<FieldErrors>({})
  const [advanced, setAdvanced] = useState(false)
  const [compared, setCompared] = useState(false)
  const [enteredUsername, setUsername] = useState<string | null>(null)
  const [password, setPassword] = useState('')
  const [invite, setInvite] = useState('')
  const pastedInvitation = useRef(false)
  const mounted = useRef(true)
  const retryConnection = useRef(useAppStore.getState().reconnectAfterTrust)
  const profileRead = useRef<Promise<void> | null>(null)
  const revision = useRef(0)
  const canRegister = probe?.registrationMode === 'invite' || probe?.registrationMode === 'open'
  const changedPin = !!probe?.previousFingerprint && probe.previousFingerprint !== probe.fingerprint
  const savedServer = target && servers.find((s) => matchesServer(s, target))
  const knownUsername = selected ? selected.username : choices ? null : savedServer?.profileUsername
  const profileSupported =
    localProfile !== undefined && probe?.capabilities?.includes('profileSignIn') === true
  const legacyMode = server || savedServer || !canRegister ? 'login' : 'register'
  const offerProfileFirst =
    (!server || !!intent) &&
    profileSupported &&
    (savedServer ? knownUsername && localProfile : canRegister || localProfile)
  const mode = chosenMode ?? (offerProfileFirst ? 'profile' : legacyMode)
  const wantsProfile = mode === 'profile'
  const picking =
    step === 'auth' &&
    !!choices?.profiles.length &&
    !selected &&
    !recovery &&
    chosenMode !== 'login' &&
    chosenMode !== 'register'
  const recovering = step === 'auth' && !!recovery
  const returningProfile = wantsProfile && (!!knownUsername || !canRegister)
  const needsInvite = mode !== 'login' && !returningProfile && probe?.registrationMode === 'invite'
  const username =
    wantsProfile && knownUsername
      ? knownUsername
      : (enteredUsername ?? (wantsProfile ? suggestedUsername(localProfile) : ''))
  const invalidFocus = useRef<Field | undefined>(undefined)
  const form = useRef<HTMLFormElement>(null)

  useEffect(() => {
    mounted.current = true
    let active = true
    if (!server || intent) {
      profileRead.current = getLocalProfile()
        .then((name) => {
          if (active) setLocalProfile(name)
        })
        .catch(() => {
          // Platforms without a profile store still have server-account sign-in.
        })
    }
    const previous = document.activeElement as HTMLElement | null
    const modal = dialog.current
    modal?.showModal()
    return () => {
      active = false
      mounted.current = false
      modal?.close()
      if (previous?.isConnected && previous !== document.body) previous.focus()
      else if (server && useAppStore.getState().selectedServerId === server.id)
        document.querySelector<HTMLButtonElement>('.saved-server-actions .primary')?.focus()
      else if (!useAppStore.getState().servers.length)
        document.querySelector<HTMLButtonElement>('.add-server')?.focus()
    }
  }, [server, intent])

  function focusField(name: Field) {
    const input = form.current?.elements.namedItem(name)
    if (input instanceof HTMLInputElement) input.focus()
  }
  useEffect(() => {
    if (step === 'trust' || (step === 'address' && server))
      dialog.current?.querySelector<HTMLElement>('h2')?.focus()
    else if (
      picking ||
      recovering ||
      (step === 'auth' && wantsProfile && (!localProfile || returningProfile))
    )
      dialog.current?.querySelector<HTMLElement>('h2')?.focus()
    else
      focusField(step === 'address' ? 'address' : step === 'profile' ? 'profileName' : 'username')
  }, [step, mode, wantsProfile, localProfile, returningProfile, server, picking, recovering])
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
    revision.current++
    setChecking(false)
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
  async function continueSignIn() {
    if (!server || !retryConnection.current) {
      setStep('auth')
      return
    }
    setPending(true)
    try {
      const result = await reconnect(server)
      useAppStore.getState().applyReconnectResult(result)
      if (mounted.current) close(false)
    } catch (e) {
      if (!mounted.current) return
      const failure = e as Partial<ApiError>
      const changedAgain = !!failure.fingerprint
      retryConnection.current = changedAgain
      setStep(changedAgain ? 'address' : 'auth')
      if (!changedAgain && server.profileSelection) {
        try {
          setChoices(await getServerProfiles(server))
          setMode('profile')
          if (failure.code === 'server_1' || failure.code === 'membership_changed')
            setRecovery('declined')
          else if (
            ['profile_missing', 'membership_missing', 'profile_locked'].includes(failure.code ?? '')
          )
            setRecovery('missing')
          else setError(friendlyError(e))
        } catch (loadError) {
          setError(friendlyError(loadError))
        }
      } else setError(friendlyError(e))
    } finally {
      if (mounted.current) setPending(false)
    }
  }
  async function findServer(domain = false) {
    if (checking || pending) return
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
    const request = ++revision.current
    setChecking(true)
    // Switching from a saved pin changes trust on disk. Keep its target fixed until it completes.
    if (domain) setPending(true)
    try {
      const found = await (domain ? enablePublicCertificate(input) : probeServer(input))
      if ((!server || intent) && found.capabilities?.includes('profileSignIn')) {
        await profileRead.current
        if (isTauri()) {
          const list = await getServerProfiles(input)
          if (!mounted.current || request !== revision.current) return
          setChoices(list)
          if (list.unavailable && !list.conflict) setRecovery('missing')
          if (list.profiles.length || intent) setMode('profile')
        }
      }
      if (!mounted.current || request !== revision.current) return
      setRetryDomain(false)
      setProbe(found)
      setTarget(input)
      setCompared(false)
      if (found.trusted) await continueSignIn()
      else setStep('trust')
    } catch (e) {
      if (mounted.current && request === revision.current) {
        setRetryDomain(domain)
        setError(friendlyError(e))
      }
    } finally {
      if (mounted.current && request === revision.current) {
        setChecking(false)
        setPending(false)
      }
    }
  }
  const checkedOnOpen = useRef(false)
  const checkSavedAddress = useEffectEvent(() => void findServer())
  useEffect(() => {
    if (server && !checkedOnOpen.current) {
      checkedOnOpen.current = true
      checkSavedAddress()
    }
  }, [server])
  async function trust() {
    if (!probe || !target) return
    if (!compared) {
      reportErrors({ compared: 'Compare the fingerprint with your host before continuing.' })
      return
    }
    setPending(true)
    setError('')
    try {
      await approveFingerprint({
        host: target.host,
        port: target.port,
        fingerprint: probe.fingerprint,
      })
      if (mounted.current) await continueSignIn()
    } catch (e) {
      if (mounted.current) setError(friendlyError(e))
    } finally {
      if (mounted.current) setPending(false)
    }
  }
  function openProfileSetup() {
    setError('')
    setErrors({})
    setStep('profile')
  }
  async function saveProfile() {
    const name = profileName.trim()
    if (!name || [...name].length > 64) {
      reportErrors({ profileName: 'Choose a profile name between 1 and 64 characters.' })
      return
    }
    setPending(true)
    setError('')
    try {
      const created = await createLocalProfile(name)
      if (mounted.current) {
        setLocalProfile(created)
        if (target && choices) {
          const list = await getServerProfiles(target)
          if (!mounted.current) return
          setChoices(list)
          setSelected(list.profiles.find((p) => p.id === 'primary'))
          setMode('profile')
        }
        setStep(target ? 'auth' : 'address')
      }
    } catch (e) {
      if (mounted.current) setError(friendlyError(e))
    } finally {
      if (mounted.current) setPending(false)
    }
  }
  function switchMode(next: JoinMode) {
    setRecovery(null)
    setAlternative(null)
    setMode(next)
    setPassword('')
    setErrors({})
    setError('')
  }
  async function authenticate() {
    if (!target || !probe || pending) return
    if (wantsProfile && !localProfile) {
      openProfileSetup()
      return
    }
    // A returning member can prove ownership without another invitation.
    const invalid = returningProfile
      ? {}
      : accountErrors(
          username,
          wantsProfile ? null : password,
          mode !== 'login',
          needsInvite && !wantsProfile,
          invite,
        )
    reportErrors(invalid)
    if (Object.keys(invalid).length) return
    setPending(true)
    setError('')
    try {
      const result = await connect({
        ...target,
        ...(wantsProfile && selected
          ? {
              profileId: selected.id,
              ...(remember && choices ? { rememberRevision: choices.revision } : {}),
            }
          : {}),
        username: returningProfile ? '' : username.trim(),
        password: wantsProfile ? '' : password,
        mode: wantsProfile && knownUsername ? 'linkedProfile' : mode,
        inviteCode: needsInvite ? invite.trim() : '',
      })
      if (mounted.current) {
        setPassword('')
        add(result, target)
        void getSnapshot()
          .then((s) => useAppStore.getState().hydrate(s.servers))
          .catch(() => undefined)
      }
    } catch (e) {
      if (!mounted.current) return
      const failure = e as Partial<ApiError>
      setPassword('')
      if (failure.fingerprint) {
        // Rediscover the replacement certificate's name, logo and capabilities.
        changeServer()
        await findServer()
      } else if (
        needsInvite &&
        failure.code === 'server_4' &&
        /invite/i.test(failure.message ?? '')
      ) {
        reportErrors({ invite: 'This invite was rejected. Ask your host for a new code.' })
      } else if (!returningProfile && mode !== 'login' && failure.code === 'server_6') {
        reportErrors({ username: friendlyError(e) })
      } else if (wantsProfile && failure.code === 'server_1') {
        setError(
          'This server declined your profile. You can sign in with your username and password.',
        )
      } else if (failure.code === 'server_1') {
        reportErrors({ password: friendlyError(e) })
      } else setError(friendlyError(e))
    } finally {
      if (mounted.current) setPending(false)
    }
  }
  async function pick(profile: ProfileChoice) {
    if (!target || !choices || pending) return
    setError('')
    setMode('profile')
    setLocalProfile(profile.name)
    setUsername(null)
    if (!profile.username) {
      setSelected(profile)
      return
    }
    setPending(true)
    try {
      const result = await connect({
        ...target,
        mode: 'linkedProfile',
        profileId: profile.id,
        username: '',
        password: '',
        inviteCode: '',
        ...(remember ? { rememberRevision: choices.revision } : {}),
      })
      if (mounted.current) {
        add(result, target)
        void getSnapshot()
          .then((s) => useAppStore.getState().hydrate(s.servers))
          .catch(() => {})
      }
    } catch (e) {
      if (!mounted.current) return
      const code = (e as Partial<ApiError>).code
      if (code === 'server_1' || code === 'membership_changed') {
        setFailedId(profile.id)
        setFailureName(profile.username)
        setRecovery('declined')
      } else if (['profile_missing', 'profile_locked', 'membership_missing'].includes(code ?? '')) {
        setFailedId(profile.id)
        setFailureName(profile.name)
        setRecovery('missing')
      } else if ((e as Partial<ApiError>).fingerprint) {
        changeServer()
        await findServer()
      } else {
        setError(friendlyError(e))
        if (code === 'profile_choice_changed') {
          setRemember(false)
          try {
            setChoices(await getServerProfiles(target))
          } catch (loadError) {
            setError(friendlyError(loadError))
          }
        }
      }
    } finally {
      if (mounted.current) setPending(false)
    }
  }
  function changeServer() {
    setSelected(undefined)
    setChoices(undefined)
    setRemember(false)
    setRecovery(null)
    setStep('address')
    setMode(null)
    setProbe(null)
    setTarget(null)
    setCompared(false)
    setPassword('')
    if (!pastedInvitation.current) setInvite('')
    setError('')
    setErrors({})
  }
  function submit(event: FormEvent) {
    event.preventDefault()
    if (pending || checking) return
    if (step === 'profile') void saveProfile()
    else if (step === 'address') void findServer(retryDomain)
    else if (step === 'trust') void trust()
    else if (!picking && !recovering) void authenticate()
  }

  const { title, description, action } = {
    profile: {
      title: 'Choose your profile name',
      description:
        'Sideband keeps your profile on this computer. Use it to join servers that support profile sign-in.',
      action: 'Create profile',
    },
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
    auth: wantsProfile
      ? {
          title: localProfile
            ? `${returningProfile ? 'Sign in to' : 'Join'} ${probe?.name}`
            : 'Join with a local profile',
          description: localProfile
            ? ''
            : 'Choose a name once and use your profile to sign in to compatible servers.',
          action: knownUsername
            ? `Connect as ${knownUsername}`
            : returningProfile
              ? 'Sign in with profile'
              : localProfile
                ? 'Join with profile'
                : 'Create a local profile',
        }
      : {
          title: mode === 'register' ? 'Create your account' : `Sign in to ${probe?.name}`,
          description:
            mode === 'register'
              ? 'Create a username and password for this community.'
              : 'Use your username and password for this community.',
          action: mode === 'register' ? 'Create account and join' : 'Sign in',
        },
  }[step]
  return (
    <dialog
      ref={dialog}
      className="join-server"
      data-first={firstServer || undefined}
      data-picker={picking || recovering || undefined}
      data-auth={step === 'auth' || (step === 'address' && server) ? true : undefined}
      aria-labelledby="connect-title"
      onCancel={(e) => {
        e.preventDefault()
        if (!pending) close(false)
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
      {profileEntry && (
        <ProfileSettings
          initialSection={profileEntry}
          close={() => setProfileEntry(null)}
          onRestored={(name) => {
            setLocalProfile(name)
            setProfileEntry(null)
            if (useAppStore.getState().servers.length > 0) close(false)
          }}
        />
      )}
      <header className="join-header">
        <span className="join-brand">
          <img src="/brand/sideband-mark.svg" alt="" width="28" height="28" />
          Sideband
        </span>
        <ol aria-label="Joining a server">
          {(step === 'profile'
            ? ['Profile', 'Server', 'Chat']
            : ['Server', wantsProfile || picking || recovering ? 'Profile' : 'Account', 'Chat']
          ).map((label, i) => (
            <li key={label} aria-current={(step === 'auth' ? 1 : 0) === i ? 'step' : undefined}>
              {label}
            </li>
          ))}
        </ol>
        <button
          type="button"
          className="join-close"
          aria-label="Close"
          disabled={pending}
          onClick={() => close(false)}
        >
          <X size={18} />
        </button>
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
            {step === 'auth' && (
              <p className="join-certificate">
                {probe?.publicCertificate
                  ? 'Verified domain certificate'
                  : 'Trusted server fingerprint'}
              </p>
            )}
            <h2 tabIndex={-1} id="connect-title">
              {recovering
                ? recovery === 'missing'
                  ? 'Your default profile is unavailable'
                  : `${probe?.name} declined sign-in`
                : picking
                  ? 'Choose a profile'
                  : step === 'auth' && choices && wantsProfile && !localProfile
                    ? `Join ${probe?.name}`
                    : title}
            </h2>
            {picking && choices && (
              <>
                <p className="join-intro">
                  {alternative
                    ? 'Select a membership for this visit.'
                    : choices.conflict
                      ? `Your computers remembered different profiles for ${probe?.name}.`
                      : choices.profiles.some((p) => !p.username)
                        ? `Select the profile you want to use on ${probe?.name}.`
                        : 'Select the membership you want to connect with.'}
                </p>
                {!alternative && (
                  <label className="remember-profile">
                    <input
                      type="checkbox"
                      aria-labelledby="picker-remember-label"
                      aria-describedby="picker-remember-description"
                      checked={remember}
                      disabled={pending}
                      onChange={(e) => setRemember(e.target.checked)}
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
                  choose={(p) => void pick(p)}
                />
                {alternative ? (
                  <button
                    type="button"
                    className="join-link"
                    onClick={() => {
                      setRecovery(alternative)
                      setAlternative(null)
                    }}
                  >
                    Back
                  </button>
                ) : (
                  <button
                    className="join-link"
                    disabled={pending}
                    type="button"
                    onClick={() => switchMode('login')}
                  >
                    Sign in with username and password
                  </button>
                )}
              </>
            )}
            {recovering && (
              <>
                <p className="join-intro">
                  {recovery === 'missing'
                    ? `This computer can’t open ${choices?.unavailableName ?? failureName ?? 'your remembered profile'}. Link that profile from another device, or choose an available membership.`
                    : `The server declined @${failureName}. Check your membership with the server admin or choose how to sign in.`}
                </p>
                <div className="join-actions">
                  {recovery === 'missing' && (
                    <button
                      type="button"
                      className="join-primary"
                      onClick={() => setProfileEntry('join')}
                    >
                      Link this computer
                    </button>
                  )}
                  {!!alternatives?.length && (
                    <button
                      type="button"
                      className={recovery === 'missing' ? 'join-link' : 'join-primary'}
                      onClick={() => {
                        setAlternative(recovery)
                        setRecovery(null)
                        setSelected(undefined)
                        setRemember(false)
                        setMode('profile')
                      }}
                    >
                      Choose a profile
                    </button>
                  )}
                </div>
                <button type="button" className="join-link" onClick={() => switchMode('login')}>
                  Sign in with username and password
                </button>
              </>
            )}
            {!picking && !recovering && description && (
              <p className="join-intro">
                {step === 'auth' && choices && wantsProfile && !localProfile
                  ? 'Create a Sideband profile or sign in with an existing server username.'
                  : description}
              </p>
            )}
            {step === 'auth' && !picking && !recovering && wantsProfile && localProfile && (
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
            {step === 'profile' && (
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
            {step === 'address' && !server && (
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
            {step === 'trust' && probe && (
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
            {step === 'auth' && !picking && !recovering && (
              <>
                {(!wantsProfile || (localProfile && !returningProfile)) && (
                  <JoinField
                    name="username"
                    label="Username"
                    autoComplete="username"
                    value={username}
                    onChange={setUsername}
                    disabled={pending}
                    issue={errors.username}
                    hint={
                      wantsProfile || (mode === 'register' && !profileSupported && !server)
                        ? '3–32 lowercase letters, digits, underscores or dots.'
                        : undefined
                    }
                  />
                )}
                {!wantsProfile && (
                  <JoinField
                    name="password"
                    label="Password"
                    autoComplete={mode === 'register' ? 'new-password' : 'current-password'}
                    value={password}
                    onChange={setPassword}
                    disabled={pending}
                    issue={errors.password}
                    hint={
                      mode === 'register' && !profileSupported && !server
                        ? 'Use a unique password. Aim for 16 or more characters.'
                        : undefined
                    }
                  />
                )}
                {needsInvite && (!wantsProfile || localProfile) && (
                  <JoinField
                    name="invite"
                    label="Invite code"
                    required={!wantsProfile}
                    value={invite}
                    onChange={setInvite}
                    disabled={pending}
                    issue={errors.invite}
                  />
                )}
              </>
            )}
            {step === 'auth' && selected && wantsProfile && !returningProfile && (
              <label className="remember-profile">
                <input
                  type="checkbox"
                  checked={remember}
                  disabled={pending}
                  onChange={(e) => setRemember(e.target.checked)}
                />
                Remember for this server
              </label>
            )}
            {error && (
              <p role="alert" className="join-error">
                {error}
              </p>
            )}
            {!picking && !recovering && !(step === 'address' && server && !error) && (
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
                {step === 'address' && !server && localProfile === null && (
                  <button
                    type="button"
                    className="join-link"
                    disabled={pending || checking}
                    onClick={openProfileSetup}
                  >
                    Create a local profile
                  </button>
                )}
                {step === 'address' && !server && localProfile === null && (
                  <button
                    type="button"
                    className="join-link"
                    disabled={pending || checking}
                    onClick={() => setProfileEntry('join')}
                  >
                    Link this computer
                  </button>
                )}
                {step === 'address' && !server && localProfile === null && (
                  <button
                    type="button"
                    className="join-link"
                    disabled={pending || checking}
                    onClick={() => setProfileEntry('restore')}
                  >
                    Restore from backup
                  </button>
                )}
                {step === 'auth' && wantsProfile && (
                  <button
                    type="button"
                    className="join-link"
                    disabled={pending}
                    onClick={() => switchMode('login')}
                  >
                    Sign in with username and password
                  </button>
                )}
                {step === 'auth' && !wantsProfile && canRegister && (
                  <button
                    type="button"
                    className="join-link"
                    disabled={pending}
                    onClick={() => switchMode(mode === 'login' ? 'register' : 'login')}
                  >
                    {mode === 'register'
                      ? 'Sign in with username and password'
                      : 'Create an account'}
                  </button>
                )}
              </div>
            )}
            {step === 'auth' &&
              !picking &&
              !recovering &&
              !server &&
              !wantsProfile &&
              profileSupported &&
              (canRegister || localProfile) && (
                <button
                  type="button"
                  className="join-link join-profile-option"
                  disabled={pending}
                  onClick={() => switchMode('profile')}
                >
                  Use a local profile
                </button>
              )}
            {checking && (
              <span className={server ? 'join-checking' : 'sr-only'} role="status">
                Checking server…
              </span>
            )}
            {(!server || !!selected) &&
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
                      setSelected(undefined)
                      setMode('profile')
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
