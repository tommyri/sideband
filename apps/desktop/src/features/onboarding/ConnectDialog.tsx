import { ServerPasswordDialog } from './ServerPasswordDialog'
import { passwordProblem, type PasswordInput, type PasswordProblem } from './serverPassword'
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
import { ChevronRight } from 'lucide-react'
import { approveFingerprint, connect, probeServer, enablePublicCertificate } from '../../lib/api'
import type { ApiError, ConnectInput, ProbeInput, ServerSummary } from '../../lib/bindings'
import { refreshServers, useAppStore } from '../../store/app-store'
import {
  accountErrors,
  friendlyError,
  InvalidHttpsPort,
  parseAddress,
  profileNameIssue,
  usernameTypingIssue,
  type AccountField,
} from './validation'
import { ServerIdentity } from '../../components/ServerIdentity'
import { parseInvitationLink, parseServerInvitation } from './invitation-link'
import type { AppLink, Invitation } from './app-links'
import {
  ConnectionStopped,
  FirstTrust,
  InvitationReview,
  JoinHeader,
  ReplaceInvitation,
} from './ServerChecks'
import { serverStop, type ServerStop } from './server-check'
import { ProfileSettings } from '../profile/ProfileSettings'
import { ProfileImage } from '../profile/ProfileImage'
import { useProfileDetails } from '../profile/details'
import './onboarding.css'
import { createLocalProfile, getLocalProfile } from './localProfile'
import { getServerProfiles } from './server-profile-api'
import { ProfileRows } from './ServerProfiles'
import type { ProfileChoices } from '../../lib/generated/ProfileChoices'
import type { ProfileChoice } from '../../lib/generated/ProfileChoice'
import { isTauri } from '../../lib/tauri'
import { reconnect } from './reconnect'
import { ConnectionHelp } from './ConnectionHelp'
import { connectionReason, type Reason } from './connectionFailure'
import { liveIdentity, serverName } from '../../lib/serverName'

type Field = AccountField | 'address' | 'httpsPort' | 'profileName'
type FieldErrors = Partial<Record<Field, string>>

function matchesServer(server: ServerSummary, input: ProbeInput) {
  return server.host.toLowerCase() === input.host && server.port === input.port
}

function JoinField({
  name,
  label,
  caption,
  value,
  onChange,
  onPaste,
  hint,
  placeholder,
  issue,
  disabled,
}: {
  name: Field
  label: string
  caption?: string
  value: string
  onChange: (value: string) => void
  onPaste?: (event: ClipboardEvent<HTMLInputElement>) => void
  hint?: string
  placeholder?: string
  issue?: string
  disabled: boolean
}) {
  const description = [caption && `join-${name}-caption`, (issue || hint) && `join-${name}-hint`]
    .filter(Boolean)
    .join(' ')
  return (
    <div className="join-field">
      <div className="join-label">
        <label htmlFor={`join-${name}`}>{label}</label>
        {caption && <span id={`join-${name}-caption`}>{caption}</span>}
      </div>
      <input
        id={`join-${name}`}
        name={name}
        type="text"
        value={value}
        disabled={disabled}
        required={name !== 'httpsPort'}
        inputMode={name === 'httpsPort' ? 'numeric' : undefined}
        spellCheck={false}
        autoCapitalize="none"
        autoComplete="off"
        aria-invalid={!!issue}
        aria-describedby={description || undefined}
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

type Delivery = { incoming?: AppLink; consume?: () => void }

export function ConnectDialog({ incoming, consume }: Delivery) {
  const open = useAppStore((s) => s.connectOpen)
  const server = useAppStore((s) => s.connectServer)
  const link = incoming?.kind === 'pair' ? incoming.value : ''
  const pairing = {
    link,
    clear: () => {
      if (link) consume?.()
    },
  }
  useEffect(() => {
    if (incoming && !link && !open) useAppStore.getState().setConnectOpen(true)
  }, [incoming, open, link])
  if (open)
    return (
      <Onboarding
        key={server?.id ?? ''}
        server={server}
        pairing={pairing}
        incoming={link || server ? undefined : incoming}
        consume={consume}
      />
    )
  if (!pairing.link) return null
  return (
    <ProfileSettings
      key={pairing.link}
      initialSection="join"
      invitation={pairing.link}
      close={pairing.clear}
    />
  )
}

function Onboarding({
  server,
  pairing,
  incoming,
  consume,
}: Delivery & {
  server: ServerSummary | null
  pairing: { link: string; clear: () => void }
}) {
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
  const [intent] = useState(() => useAppStore.getState().pickerIntent)
  const enrolling = intent === 'join'
  const [flow] = useState(() => createJoinFlow(server, intent === 'join' ? null : intent))
  const {
    step,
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
  const { target, probe: found, choices } = destination ?? {}
  const probe = step === 'auth' && target && found ? liveIdentity(servers, target, found) : found
  const localProfile = selected?.name ?? storedName
  const [haveProfile, setHaveProfile] = useState(false)
  const alternatives = choices?.profiles.filter((p) => p.id !== failedId && p.username)
  const profile = useProfileDetails((s) => s.profile)
  const [profileName, setProfileName] = useState('')
  const active = operation?.kind
  const profileEntry = active === 'join' || active === 'restore' ? active : null
  // A device link can arrive while naming a profile. Keep the pending
  // invitation mounted underneath the pairing dialog.
  useEffect(() => {
    if (pairing.link && !active && storedName !== undefined) flow.begin('join')
  }, [pairing.link, active, flow, storedName])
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
  const [failure, setFailure] = useState<{
    reason: Reason
    member?: ProfileChoice
    reconnect?: boolean
  }>()
  const [errors, setErrors] = useState<FieldErrors>({})
  const [advanced, setAdvanced] = useState(false)
  const [stopped, setStopped] = useState<ServerStop>()
  const [invitation, setInvitation] = useState<Invitation>()
  const [replacement, setReplacement] = useState<Invitation>()
  const [usernames, setUsernames] = useState<Record<string, string>>({})
  const profileId = selected?.id ?? 'primary'
  const [invite, setInvite] = useState('')
  const [prompt, setPrompt] = useState<{ member?: ProfileChoice; problem: PasswordProblem }>()
  const [editingCode, setEditingCode] = useState(false)
  const retryConnection = useRef(useAppStore.getState().reconnectAfterTrust)
  const canRegister = probe?.registrationMode === 'invite' || probe?.registrationMode === 'open'
  const reviewing = step === 'address' && !!invitation
  const firstTrust = step === 'trust'
  const savedServer = target && servers.find((s) => matchesServer(s, target))
  const knownUsername = selected ? selected.username : choices ? null : savedServer?.profileUsername
  const profileCapable = probe?.capabilities?.includes('profileSignIn') === true
  const loadingProfile = !server && localProfile === undefined && !profileError
  const picking = step === 'auth' && !!choices?.profiles.length && !selected && !recovery
  const recovering = step === 'auth' && !!recovery
  const returningProfile = !!knownUsername || !canRegister
  const needsInvite = !returningProfile && probe?.registrationMode === 'invite'
  const unsupported = step === 'auth' && !profileCapable
  const username = usernames[profileId] ?? ''
  // Derived from the value: the form clears stored field errors on every edit.
  const usernameTypingError = returningProfile ? undefined : usernameTypingIssue(username)
  // Certificate review and a saved session's reconnect work without a profile.
  const unsupportedPlatform = profileError?.code === 'profile_unsupported'
  const profileBlocked = !!profileError && step !== 'trust' && !(step === 'address' && !!server)
  const showForm = !profileBlocked && !loadingProfile
  const verified = !!destination?.probe.trusted
  const showIdentity = step === 'auth' || step === 'profile'
  // A closed server cannot enroll a new profile even with an invitation.
  const existingProfile = step === 'profile' && (haveProfile || !canRegister)
  const registering =
    showIdentity && !existingProfile && !returningProfile && !picking && !recovering && !unsupported
  // An older backup can lack the membership record. An existing key may
  // still sign in without a code. A brand new profile never can.
  const codeRequired = needsInvite && (step === 'profile' || !!invitation || enrolling)
  const nameIssue = step === 'profile' ? profileNameIssue(profileName) : undefined
  const accountIssues = registering
    ? accountErrors(username, codeRequired, invite, probe?.name)
    : {}
  const invalidJoin = !!(
    nameIssue ||
    accountIssues.username ||
    accountIssues.invite ||
    errors.username ||
    errors.invite
  )
  // Known members connect from their rows. New profiles choose Remember
  // only at confirmation unless the mixed picker already offered it.
  const rememberInPicker =
    !enrolling &&
    choices &&
    (choices.profiles.length > 1 || choices.conflict || picking) &&
    choices.profiles.some((p) => p.username)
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
        if (name && flow.state.getState().step === 'profile') {
          profileReady(name)
          return
        }
        flow.send({ type: 'profileRead', name })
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
    if (failure) return // The recovery actions manage their own focus.
    if (existingProfile && !profileBlocked)
      form.current?.querySelector<HTMLButtonElement>('.join-existing-actions button')?.focus()
    else if (reviewing && !profileBlocked)
      form.current?.querySelector<HTMLButtonElement>('button[type="submit"]')?.focus()
    else if (step === 'trust' || (step === 'address' && server))
      dialog.current?.querySelector<HTMLElement>('h2')?.focus()
    else if (
      profileBlocked ||
      unsupported ||
      picking ||
      recovering ||
      (step === 'auth' && (!localProfile || returningProfile))
    )
      dialog.current?.querySelector<HTMLElement>('h2')?.focus()
    else
      focusField(step === 'address' ? 'address' : step === 'profile' ? 'profileName' : 'username')
  }, [
    step,
    existingProfile,
    reviewing,
    invitation,
    localProfile,
    returningProfile,
    server,
    picking,
    recovering,
    profileBlocked,
    unsupported,
    failure,
  ])
  // After a native request, wait until the inputs are enabled again before focusing the error.
  useEffect(() => {
    if (invalidFocus.current && !pending) {
      focusField(invalidFocus.current)
      invalidFocus.current = undefined
    }
  }, [errors, pending, editingCode])

  function reportErrors(issues: FieldErrors) {
    invalidFocus.current = Object.keys(issues)[0] as Field | undefined
    setErrors(issues)
  }
  function editAddress(value: string, https = false) {
    flow.cancel()
    setPrompt(undefined)
    setFailure(undefined)
    setRetryDomain(false)
    setError('')
    setErrors({})
    flow.send({ type: 'address' })
    setInvite('')
    setEditingCode(false)
    setInvitation(undefined)
    setUsernames({})
    setHaveProfile(false)
    setProfileName('')
    if (https) {
      setHttpsPort(value)
      return
    }
    setAddress(value)
    if (invitation) setHttpsPort('')
  }

  function review(next: Invitation) {
    editAddress(next.address)
    setInvitation(next)
    setHttpsPort(next.httpsPort)
    setInvite(next.code)
    setAdvanced(false)
    setReplacement(undefined)
  }

  // A second link must not redirect a pending request or interrupt a
  // restore, pairing session, trust write or sign-in already in flight.
  const receive = useEffectEvent((link: AppLink) => {
    if (link.kind === 'pair') return
    consume?.()
    if (link.kind === 'invalid') {
      if (!address && !invitation)
        reportErrors({
          address: 'This link is incomplete or invalid. Ask your host for the full link.',
        })
      return
    }
    const next = link.invitation
    if (!invitation && !address) return review(next)
    if (
      invitation &&
      next.address === invitation.address &&
      next.httpsPort === invitation.httpsPort &&
      next.identity === invitation.identity &&
      next.code === invitation.code
    )
      return
    setReplacement(next)
  })
  useEffect(() => {
    if (
      !loadingProfile &&
      incoming &&
      !replacement &&
      !stopped &&
      !pending &&
      !profileEntry &&
      active !== 'read'
    ) {
      // The pairing sheet and its modal focus must finish closing before
      // reviewing a waiting server link. Discard delivery on unmount.
      let live = true
      queueMicrotask(() => {
        if (live) receive(incoming)
      })
      return () => {
        live = false
      }
    }
  }, [loadingProfile, incoming, replacement, stopped, pending, profileEntry, active])

  function pasteAddress(event: ClipboardEvent<HTMLInputElement>) {
    const text = event.clipboardData.getData('text/plain').trim()
    const message = /[\r\n]/.test(text)
    if (!message && !/^(?:sideband:|https?:)/i.test(text)) return
    event.preventDefault()
    try {
      const next = message ? parseServerInvitation(text) : parseInvitationLink(text)
      review(next)
    } catch (error) {
      reportErrors({ address: friendlyError(error) })
    }
  }

  function stopOrReport(reason: unknown) {
    const stop = serverStop(reason)
    if (stop) setStopped(stop)
    else setError(friendlyError(reason))
  }

  function connectionFailed(error: unknown, member?: ProfileChoice) {
    const code = (error as Partial<ApiError> | null)?.code
    const reason = connectionReason(code)
    if (serverStop(error)) stopOrReport(error)
    else if (reason) setFailure({ reason, member })
    else if (code === 'invalid_server' && !server && !invitation && step === 'address')
      reportErrors({ address: friendlyError(error) })
    else setError(friendlyError(error))
  }

  function refreshChoices(target: ProbeInput, done: (list: ProfileChoices) => void) {
    void flow.run(
      'choices',
      () => getServerProfiles(target),
      (list) => {
        if (!enrolling) return done(list)
        const available = list.profiles.filter((p) => !p.username)
        if (!available.length) {
          setError('Create or link another profile in Your profiles first.')
          return
        }
        done({ ...list, profiles: available, unavailable: false, conflict: false, defaultId: null })
      },
      (e) => setError(friendlyError(e)),
    )
  }
  function continueSignIn() {
    if (!flow.state.getState().destination?.probe.trusted) flow.send({ type: 'approved' })
    if (!server || !retryConnection.current) return
    setFailure(undefined)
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
        const issue = connectionReason(failure?.code)
        retryConnection.current = !!failure?.fingerprint || !!issue
        if (serverStop(e) || failure?.fingerprint) {
          stopOrReport(e)
        } else if (accessFailure(failure?.code)) {
          flow.send({ type: 'blocked', failure })
        } else if (issue) {
          setFailure({ reason: issue, reconnect: true })
        } else if (server.profileSelection) {
          refreshChoices(server, (choices) => {
            flow.send({ type: 'refresh', choices })
            const problem = passwordProblem(failure?.code)
            const member = choices.profiles.find(
              (p) => p.id === server.profileSelection?.defaultId && p.username,
            )
            if (problem && member) {
              setPrompt({ member, problem })
              return
            }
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
    setFailure(undefined)
    setError('')
    setErrors({})
    if (flow.state.getState().destination?.probe.trusted && !domain) {
      flow.send({ type: 'approved' })
      return
    }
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
    // Only the destination and its expected identity cross discovery. Never send the code.
    void flow.run(
      domain ? 'domain' : 'discover',
      () =>
        domain
          ? enablePublicCertificate(input)
          : invitation
            ? probeServer(input, invitation.identity)
            : probeServer(input),
      (found) => {
        if (found.previousFingerprint && found.previousFingerprint !== found.fingerprint) {
          setStopped({
            kind: 'changed',
            saved: found.previousFingerprint,
            received: found.fingerprint,
          })
          return
        }
        if (invitation && !found.trusted) {
          setStopped({ kind: invitation.identity === 'public' ? 'domain' : 'mismatch' })
          return
        }

        const proceed = (list?: ProfileChoices) => {
          setRetryDomain(false)
          flow.send({ type: 'found', destination: { target: input, probe: found, choices: list } })
          if (found.trusted) continueSignIn()
        }
        if (found.capabilities?.includes('profileSignIn') && isTauri()) {
          refreshChoices(input, proceed)
        } else proceed()
      },
      (e) => {
        setRetryDomain(domain)
        connectionFailed(e)
      },
    )
  }
  function trust() {
    if (!probe || !target || invitation || probe.previousFingerprint || probe.publicCertificate)
      return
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
      stopOrReport,
    )
  }
  function profileReady(name: string, created = false) {
    function ready(choices?: ProfileChoices) {
      flow.send({ type: 'profileReady', name, choices })
      if (!created) return
      // Only the profile just created was approved for this join. A linked
      // membership, a sync conflict or another profile needs a fresh choice.
      const { selected } = flow.state.getState()
      if (choices && (selected?.id !== 'primary' || selected.name !== name || selected.username))
        return
      if (remember) flow.send({ type: 'remember', checked: true })
      join()
    }
    // Creating, pairing or restoring may change the complete set of
    // memberships and the preference revision for this particular server.
    if (target && isTauri()) {
      void flow.run(
        'choices',
        () => getServerProfiles(target),
        ready,
        (failure) => flow.send({ type: 'blocked', failure }),
      )
    } else {
      ready()
      if (!address && useAppStore.getState().servers.length) close(false)
    }
  }
  function saveProfile() {
    setError('')
    void flow.run(
      'create',
      () => createLocalProfile(profileName.trim()),
      (name) => profileReady(name, true),
      (failure) => {
        const code = (failure as ApiError | null)?.code
        if (code === 'profile_locked') setError('Unlock your system keyring, then try again.')
        else if (accessFailure(code) && code !== 'profile_cancelled')
          flow.send({ type: 'blocked', failure })
        else setError(friendlyError(failure))
      },
    )
  }
  function join(member?: ProfileChoice, password?: PasswordInput) {
    // The create → choices → connect sequence can finish before React
    // renders. Read the refreshed selection and revision synchronously.
    const current = flow.state.getState()
    if (!target || !probe || unsupported || current.operation || current.step !== 'auth') return
    const chosen = member ?? current.selected
    const choices = current.destination?.choices
    if (!current.localProfile && !chosen) return
    const returning = !!member || returningProfile
    const live =
      savedServer && ['connected', 'reconnecting', 'restoring'].includes(savedServer.status.kind)
    if (enrolling && (!chosen || chosen.username || !canRegister)) {
      setError('This server isn’t accepting new accounts. Check with the server admin.')
      return
    }
    if (live && returning && !enrolling) {
      setError('You’re already connected. Use Switch on Home to change the active account.')
      return
    }
    const keepSession = enrolling || !!live
    if (probe.serverPasswordRequired && !returning && !password) {
      setPrompt({ member, problem: 'required' })
      return
    }
    setFailure(undefined)
    setError('')
    void flow.run(
      'connect',
      () => {
        const input: ConnectInput = {
          ...target,
          ...password,
          ...(invitation && { invitationIdentity: invitation.identity }),
          ...(chosen
            ? {
                profileId: chosen.id,
                ...(!keepSession && current.remember && choices
                  ? { rememberRevision: choices.revision }
                  : {}),
              }
            : {}),
          username: returning ? '' : username.trim(),
          mode: member || knownUsername ? 'linkedProfile' : 'profile',
          inviteCode: !returning && needsInvite ? invite.trim() : '',
        }
        return keepSession ? connect(input, { membershipOnly: true }) : connect(input)
      },
      (result) => {
        if (!keepSession) return add(result, target)
        close(false)
        void refreshServers().catch(() => {})
      },
      (e) => {
        const failure = e as Partial<ApiError> | null
        const problem = passwordProblem(failure?.code, !!password)
        if (problem) {
          setPrompt({ member, problem })
          return
        }
        setPrompt(undefined)
        const reason = recoveryIntent(failure?.code)
        if (serverStop(e) || failure?.fingerprint) {
          stopOrReport(e)
        } else if (accessFailure(failure?.code)) {
          flow.send({ type: 'blocked', failure })
        } else if (chosen?.username && reason && reason !== 'pick') {
          flow.send({ type: 'recover', reason, profile: chosen })
        } else if (reason === 'pick' && choices) {
          setError(friendlyError(e))
          flow.send({ type: 'remember', checked: false })
          refreshChoices(target, (list) => flow.send({ type: 'refresh', choices: list }))
        } else if (
          (!returning &&
            !needsInvite &&
            failure?.code === 'server_4' &&
            /invite/i.test(failure.message ?? '')) ||
          (failure?.code === 'server_6' && /access changed/i.test(failure.message ?? ''))
        ) {
          // The server owns the final enrollment decision. Refresh only the
          // policy of this verified destination, never resubmit automatically.
          void flow.run(
            'discover',
            () => probeServer(target, invitation?.identity),
            (updated) => {
              if (!updated.trusted || updated.fingerprint !== probe.fingerprint) {
                setStopped({
                  kind: 'changed',
                  saved: probe.fingerprint,
                  received: updated.fingerprint,
                })
                return
              }
              flow.send({ type: 'policy', probe: updated })
              setError(
                updated.registrationMode === 'closed'
                  ? 'Registration is closed. Only existing members can sign in.'
                  : 'Server access changed. Review the requirements and try again.',
              )
            },
            stopOrReport,
          )
        } else if (
          !returning &&
          needsInvite &&
          failure?.code === 'server_4' &&
          /invite/i.test(failure.message ?? '')
        ) {
          setEditingCode(true)
          reportErrors({ invite: 'Ask the host for a new code, then replace this one.' })
        } else if (!returning && failure?.code === 'server_6') {
          reportErrors({ username: friendlyError(e) })
        } else if (failure?.code === 'server_1') {
          setError(
            'This server declined your profile. Check with the server admin. If your account there was deleted, remove this server and join again.',
          )
        } else connectionFailed(e, member)
      },
    )
  }
  function pick(profile: ProfileChoice) {
    if (!target || !choices || flow.state.getState().operation) return
    setError('')
    setFailure(undefined)
    if (profile.username) join(profile)
    else flow.send({ type: 'select', profile })
  }
  function cancelInvitation() {
    if (firstServer) editAddress('')
    else close(false)
  }
  function leaveFailure() {
    setFailure(undefined)
    if (server && !picking) close(false)
    else if (step !== 'address' && !picking) goBack()
  }
  function goBack() {
    if (existingProfile && canRegister) {
      setHaveProfile(false)
      return
    }
    flow.send({ type: 'back' })
    setErrors({})
    setError('')
    if (invitation && flow.state.getState().step === 'address') flow.send({ type: 'address' })
    setHaveProfile(false)
  }

  function submit(event: FormEvent) {
    event.preventDefault()
    if (stopped || replacement || flow.state.getState().operation || !showForm) return
    if (failure?.reason === 'server_9') return
    if (step === 'address') void findServer(retryDomain)
    else if (step === 'trust') void trust()
    else if (!picking && !recovering && !existingProfile && !unsupported) {
      if (nameIssue) return reportErrors({ profileName: nameIssue })
      if (invalidJoin) return reportErrors({ ...accountIssues, ...errors })
      if (step === 'profile') saveProfile()
      else join()
    }
  }

  const openHint =
    probe?.registrationMode === 'open' && !probe.serverPasswordRequired
      ? 'No invitation or server password needed.'
      : ''
  const { title, description, action } = {
    profile: {
      title: `Join ${probe?.name}`,
      description: existingProfile ? `Use your existing profile to join ${probe?.name}.` : openHint,
      action: 'Join with profile',
    },
    address: {
      title: server
        ? `Sign in to ${serverName(server)}`
        : firstServer || reviewing
          ? 'Join a server'
          : 'Add a server',
      description: server
        ? address
        : reviewing
          ? 'Continue only if you trust the person who invited you.'
          : verified
            ? `${probe?.name} is verified.${localProfile && (choices?.profiles.length ?? 0) <= 1 ? ` Continue as ${localProfile}.` : ''}`
            : 'Paste an invitation, a link or a server address.',
      action: retryDomain
        ? 'Retry domain validation'
        : error
          ? 'Try again'
          : verified
            ? 'Continue'
            : reviewing
              ? 'Check server'
              : 'Find server',
    },
    trust: {
      title: 'Trust this server?',
      description:
        'Only continue if you got this address from someone you trust. Sideband can’t verify it on its own.',
      action: 'Trust and continue',
    },
    auth: {
      title: `${localProfile && returningProfile ? 'Sign in to' : 'Join'} ${probe?.name}`,
      description: unsupported
        ? 'This server can’t sign you in with a Sideband profile yet. Ask its host to update the server.'
        : returningProfile
          ? ''
          : openHint,
      action:
        enrolling && selected
          ? 'Join as ' + selected.name
          : knownUsername
            ? `Connect as ${knownUsername}`
            : returningProfile
              ? 'Sign in with profile'
              : 'Join with profile',
    },
  }[step]
  const profileSetup = showForm && registering && step === 'profile' && !failure
  const submitButton = (
    <button
      className="join-primary"
      type="submit"
      title={profileSetup ? 'Join ' + probe?.name : undefined}
      disabled={
        checking ||
        pending ||
        (showIdentity && invalidJoin) ||
        (step === 'address' && !address.trim())
      }
    >
      {checking
        ? 'Checking server…'
        : pending
          ? 'Please wait…'
          : profileSetup && invitation
            ? 'Join ' + probe?.name
            : action}
    </button>
  )
  return (
    <dialog
      ref={dialog}
      className="join-server"
      data-first={firstServer || !!invitation || firstTrust || undefined}
      data-picker={picking || recovering || (profileBlocked && !!server) || undefined}
      data-auth={
        showIdentity || (step === 'address' && (server || unsupportedPlatform)) ? true : undefined
      }
      data-setup={(showForm && (registering || step === 'profile')) || undefined}
      aria-labelledby="connect-title"
      onCancel={(e) => {
        if (e.defaultPrevented) return
        e.preventDefault()
        if (pending || e.target !== e.currentTarget) return
        if (reviewing || (invitation && (registering || existingProfile))) cancelInvitation()
        else if (!server && showForm && step !== 'address' && !recovering) goBack()
        else close(false)
      }}
      onKeyDown={(e) => {
        if (e.key !== 'Tab' || (e.target as HTMLElement).closest('dialog') !== e.currentTarget)
          return
        // Start Tab at the first action after the picker or access error heading.
        const selector = failure
          ? 'button,input,summary,.host-summary :focus'
          : picking || profileBlocked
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
          key={profileEntry === 'join' ? pairing.link : undefined}
          initialSection={profileEntry}
          invitation={profileEntry === 'join' ? pairing.link || undefined : undefined}
          destination={
            verified && target && probe
              ? {
                  name: probe.name,
                  target,
                  hasInvite: !!invite,
                }
              : undefined
          }
          close={() => {
            if (flow.finish(operation) && profileEntry === 'join') pairing.clear()
          }}
          onRestored={(name) => {
            if (!flow.finish(operation)) return
            pairing.clear()
            setUsernames({})
            setErrors({})
            setError('')
            profileReady(name)
          }}
        />
      )}
      {stopped && (
        <ConnectionStopped
          reason={stopped}
          address={address}
          close={() => {
            setStopped(undefined)
            if (server || stopped.kind === 'changed') close(false)
            else editAddress('')
          }}
        />
      )}
      {replacement && (
        <ReplaceInvitation
          current={address}
          next={replacement.address}
          keep={() => setReplacement(undefined)}
          replace={() => review(replacement)}
        />
      )}
      <JoinHeader
        profile={showIdentity || unsupportedPlatform}
        disabled={pending}
        close={() => (invitation ? cancelInvitation() : close(false))}
      />
      <form
        ref={form}
        className={profileSetup ? 'join-profile-setup' : undefined}
        onSubmit={submit}
        noValidate
        onChange={(e) => {
          const input = e.target
          if (!(input instanceof HTMLInputElement)) return
          const field = input.name as Field
          if (errors[field])
            setErrors((current) => {
              const next = { ...current }
              delete next[field]
              return next
            })
        }}
      >
        <div className="join-scroll" key={step}>
          <div
            className="join-content"
            data-invitation={reviewing || undefined}
            data-failure={failure?.reason}
            data-first-trust={firstTrust || undefined}
          >
            {showIdentity && target && probe && !profileSetup && (
              <ServerIdentity
                {...probe}
                hasPublicIcon={!invitation && probe.hasPublicIcon}
                target={target}
              />
            )}
            {showIdentity && target && probe && !profileSetup && (
              <p className="join-certificate">
                {probe.publicCertificate
                  ? 'Verified domain'
                  : invitation
                    ? 'Matches your invitation'
                    : 'Trusted on this computer'}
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
            {profileSetup && target && probe && (
              <p className="join-certificate">
                <span>
                  {probe.publicCertificate
                    ? 'Verified domain'
                    : invitation
                      ? 'Matches your invitation'
                      : 'Trusted on this computer'}
                </span>{' '}
                ·{' '}
                <bdi>
                  {target.host}
                  {target.port === 443 ? '' : ':' + target.port}
                  {target.httpsPort !== target.port ? ' · HTTPS ' + target.httpsPort : ''}
                </bdi>
              </p>
            )}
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
                {!alternative && rememberInPicker && (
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
            {showForm && !picking && !recovering && description && (!failure || server) && (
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
            {showForm && step === 'profile' && !existingProfile && (
              <JoinField
                name="profileName"
                label="Profile name"
                caption="For your devices and backups"
                value={profileName}
                onChange={setProfileName}
                issue={errors.profileName ?? (profileName ? nameIssue : undefined)}
                disabled={pending}
              />
            )}
            {showForm && reviewing && <InvitationReview invitation={invitation} />}
            {showForm && step === 'address' && !server && !invitation && (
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
                {!failure && (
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
                )}
              </>
            )}
            {showForm && firstTrust && probe && target && (
              <FirstTrust target={target} fingerprint={probe.fingerprint} />
            )}
            {showForm && registering && (
              <>
                <JoinField
                  name="username"
                  label={`Username on ${probe?.name}`}
                  caption="What friends see"
                  value={username}
                  onChange={(value) => setUsernames((names) => ({ ...names, [profileId]: value }))}
                  disabled={pending}
                  issue={errors.username ?? usernameTypingError}
                  hint={
                    errors.invite || error || failure
                      ? undefined
                      : '3–32 lowercase letters, digits, underscores or dots.'
                  }
                />
                {(errors.invite || error) && (
                  <p className="join-error" role="alert" id="join-account-error">
                    {errors.invite || error}
                  </p>
                )}
                {needsInvite && (
                  <div className="join-code join-field">
                    {invitation && !editingCode ? (
                      <p>Invitation code included</p>
                    ) : (
                      <>
                        <label htmlFor="join-invite">Invite code</label>
                        <input
                          id="join-invite"
                          name="invite"
                          autoComplete="off"
                          spellCheck={false}
                          autoCapitalize="none"
                          value={invite}
                          onChange={(e) => setInvite(e.target.value)}
                          required={codeRequired}
                          disabled={pending}
                          aria-invalid={!!errors.invite}
                          aria-describedby={errors.invite ? 'join-account-error' : undefined}
                        />
                      </>
                    )}
                    {invitation && !errors.invite && (
                      <button
                        type="button"
                        className="join-link"
                        disabled={pending || (editingCode && !invite.trim())}
                        onClick={() => {
                          if (!editingCode) invalidFocus.current = 'invite'
                          setEditingCode(!editingCode)
                        }}
                      >
                        {editingCode ? 'Done' : 'Edit'}
                      </button>
                    )}
                  </div>
                )}
              </>
            )}
            {showForm &&
              showIdentity &&
              !existingProfile &&
              invitation &&
              !failure &&
              !probe?.publicCertificate &&
              !unsupported &&
              !recovering && (
                <p className="join-remember">
                  Joining saves this server’s identity on this computer.
                </p>
              )}
            {showForm &&
              (selected || (step === 'profile' && !existingProfile)) &&
              showIdentity &&
              !recovering &&
              !enrolling &&
              !rememberInPicker && (
                <label className="remember-profile">
                  <input
                    type="checkbox"
                    checked={remember}
                    disabled={pending}
                    onChange={(e) => flow.send({ type: 'remember', checked: e.target.checked })}
                  />
                  Remember this profile for {probe?.name}
                </label>
              )}
            {showForm && !registering && error && (
              <p role="alert" className="join-error">
                {error}
              </p>
            )}
            {showForm && failure && (
              <ConnectionHelp
                reason={failure.reason}
                step={failure.reconnect ? 'saved' : step === 'address' ? 'find' : 'join'}
                back={leaveFailure}
                cancel={invitation ? cancelInvitation : () => close(false)}
                retry={
                  failure.reconnect
                    ? continueSignIn
                    : failure.member
                      ? () => join(failure.member)
                      : undefined
                }
                disabled={pending || checking || (registering && invalidJoin)}
              />
            )}
            {showForm &&
              !failure &&
              !picking &&
              !recovering &&
              !unsupported &&
              !existingProfile &&
              !profileSetup &&
              !(step === 'address' && server && !error) && (
                <div className="join-actions">
                  {submitButton}
                  {(firstTrust || reviewing) && (
                    <button
                      className="join-secondary"
                      type="button"
                      disabled={pending}
                      onClick={reviewing ? cancelInvitation : goBack}
                    >
                      Cancel
                    </button>
                  )}
                </div>
              )}
            {showForm && existingProfile && (
              <div className="join-actions join-existing-actions">
                <button
                  type="button"
                  className="join-secondary"
                  disabled={pending}
                  onClick={() => flow.begin('join')}
                >
                  Link this computer
                </button>
                <button
                  type="button"
                  className="join-secondary"
                  disabled={pending}
                  onClick={() => flow.begin('restore')}
                >
                  Restore from backup
                </button>
              </div>
            )}
            {checking && (
              <span className={server ? 'join-checking' : 'sr-only'} role="status">
                Checking server…
              </span>
            )}
            {showForm &&
              !failure &&
              !reviewing &&
              !firstTrust &&
              !profileSetup &&
              (!server || (selected && choices && choices.profiles.length > 1)) &&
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
                  onClick={goBack}
                >
                  Back
                </button>
              ))}
          </div>
        </div>
        {profileSetup && (
          <div className="join-actions">
            {submitButton}
            <button
              type="button"
              className="join-secondary"
              disabled={pending}
              onClick={() => setHaveProfile(true)}
            >
              I already have a profile
            </button>
            <button type="button" className="join-secondary" disabled={pending} onClick={goBack}>
              Back
            </button>
          </div>
        )}
      </form>
      {prompt && probe && target && !replacement && (
        <ServerPasswordDialog
          server={probe.name}
          target={target}
          profile={prompt.member?.name ?? selected?.name ?? localProfile ?? profileName}
          username={prompt.member?.username ?? knownUsername ?? username}
          saved={
            savedServer
              ? {
                  serverId: savedServer.id,
                  profileId: prompt.member?.id ?? selected?.id ?? 'primary',
                }
              : undefined
          }
          problem={prompt.problem}
          pending={pending}
          submit={(input) => join(prompt.member, input)}
          back={() => setPrompt(undefined)}
          cancel={() => {
            setPrompt(undefined)
            cancelInvitation()
          }}
        />
      )}
    </dialog>
  )
}
