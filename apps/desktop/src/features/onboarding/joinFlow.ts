import { createStore } from 'zustand/vanilla'
import type { ApiError, ProbeInput, ServerProbe, ServerSummary } from '../../lib/bindings'
import type { ProfileChoice } from '../../lib/generated/ProfileChoice'
import type { ProfileChoices } from '../../lib/generated/ProfileChoices'

type Recovery = 'declined' | 'missing'
type Intent = 'pick' | Recovery | null
type ProfileTask = 'restore' | 'join'
type Operation =
  | 'read'
  | 'create'
  | 'discover'
  | 'domain'
  | 'choices'
  | 'trust'
  | 'reconnect'
  | 'connect'
  | ProfileTask
type Request = { kind: Operation }
type Destination = { target: ProbeInput; probe: ServerProbe; choices?: ProfileChoices }

interface JoinState {
  step: 'address' | 'trust' | 'auth' | 'profile'
  operation: Request | null
  localProfile?: string | null
  profileError?: { code: string; message: string }
  destination?: Destination
  selected?: ProfileChoice
  remember: boolean
  recovery: Recovery | null
  alternative: Recovery | null
  failedId?: string | null
  failureName?: string
}

type Event =
  | { type: 'profileRead'; name: string | null }
  | { type: 'blocked'; failure: unknown }
  | { type: 'profileReady'; name: string; choices?: ProfileChoices }
  | { type: 'policy'; probe: ServerProbe }
  | { type: 'found'; destination: Destination }
  | { type: 'approved' }
  | { type: 'refresh'; choices: ProfileChoices }
  | { type: 'select'; profile: ProfileChoice }
  | { type: 'remember'; checked: boolean }
  | { type: 'recover'; reason: Recovery; profile?: ProfileChoice }
  | { type: 'alternatives' }
  | { type: 'back' }
  | { type: 'address' }

export function recoveryIntent(code?: string): Intent {
  switch (code) {
    case 'profile_choice_changed':
      return 'pick'
    case 'server_1':
    case 'membership_changed':
      return 'declined'
    case 'profile_missing':
    case 'membership_missing':
      return 'missing'
    default:
      return null
  }
}

export function accessFailure(code?: string) {
  return (
    code === 'profile_locked' ||
    code === 'profile_cancelled' ||
    code === 'profile_key_missing' ||
    code === 'profile_unavailable' ||
    code === 'profile_unsupported'
  )
}

// Server verification comes first. A single local profile still needs explicit
// confirmation before authentication. Conflicts and recovery keep their picker.
function destinationStep(state: JoinState, destination: Destination): Partial<JoinState> {
  const { choices, probe } = destination
  if (!probe.trusted) return { step: 'trust', destination }
  const recovery = choices?.unavailable && !choices.conflict ? 'missing' : state.recovery
  const sole = choices?.profiles.length === 1 && !choices.conflict && !recovery
  const needsProfile =
    state.localProfile === null &&
    !choices?.profiles.length &&
    !recovery &&
    probe.capabilities?.includes('profileSignIn')
  return {
    destination,
    recovery,
    step: needsProfile ? 'profile' : 'auth',
    selected: sole ? choices.profiles[0] : undefined,
  }
}

// Navigation decisions have no bridge or DOM dependencies. Fields and focus stay in React.
function transition(state: JoinState, event: Event): Partial<JoinState> {
  switch (event.type) {
    case 'profileRead':
      return { localProfile: event.name, profileError: undefined }
    case 'blocked': {
      const failure = event.failure as Partial<ApiError> | null
      return {
        profileError: {
          code: failure?.code ?? 'unknown',
          message:
            failure?.code?.startsWith('profile_') && failure.message
              ? failure.message
              : 'Sideband couldn’t read your profile on this computer. Check that your system credential store is available, then try again.',
        },
      }
    }
    case 'profileReady': {
      const ready = { localProfile: event.name, profileError: undefined, remember: false }
      if (!state.destination) return { ...ready, step: 'address' }
      return {
        ...ready,
        ...destinationStep(
          { ...state, ...ready, recovery: null },
          {
            ...state.destination,
            choices: event.choices,
          },
        ),
      }
    }
    case 'policy':
      return state.destination ? { destination: { ...state.destination, probe: event.probe } } : {}
    case 'found':
      return destinationStep(state, event.destination)
    case 'approved': {
      if (!state.destination) return {}
      const { probe } = state.destination
      return destinationStep(state, { ...state.destination, probe: { ...probe, trusted: true } })
    }
    case 'refresh':
      return {
        destination: state.destination && { ...state.destination, choices: event.choices },
        remember: false,
        selected: undefined,
      }
    case 'select':
      return { selected: event.profile }
    case 'remember':
      return { remember: event.checked }
    case 'recover':
      return {
        recovery: event.reason,
        alternative: null,
        remember: false,
        failedId: event.profile?.id ?? state.failedId,
        failureName: event.profile
          ? event.reason === 'declined'
            ? (event.profile.username ?? event.profile.name)
            : event.profile.name
          : state.failureName,
      }
    case 'alternatives':
      return { alternative: state.recovery, recovery: null, selected: undefined, remember: false }
    case 'back':
      if (state.alternative) return { recovery: state.alternative, alternative: null }
      if (
        state.selected &&
        state.destination?.choices &&
        state.destination.choices.profiles.length > 1
      )
        return { selected: undefined }
      if (state.destination?.probe.trusted) return { step: 'address' }
      return transition(state, { type: 'address' })
    case 'address':
      return {
        step: 'address',
        destination: undefined,
        selected: undefined,
        remember: false,
        recovery: null,
        alternative: null,
        failedId: undefined,
        failureName: undefined,
      }
  }
}

// A dialog has one active request. Claim it synchronously, before React renders
// disabled controls. A completion can release only its own request, even if a
// retry of the same kind has started since cancellation.
export function createJoinFlow(server: ServerSummary | null, intent: Intent) {
  const state = createStore<JoinState>(() => ({
    step: 'address',
    operation: null,
    remember: false,
    recovery: intent === 'pick' ? null : intent,
    alternative: null,
    failedId: server?.profileSelection?.defaultId,
    failureName: server?.profileUsername,
  }))
  function begin(kind: Operation) {
    if (state.getState().operation) return null
    const request = { kind }
    state.setState({ operation: request })
    return request
  }
  function finish(request: Request) {
    if (state.getState().operation !== request) return false
    state.setState({ operation: null })
    return true
  }
  async function run<T>(
    kind: Operation,
    start: () => Promise<T>,
    success: (result: T) => void,
    failure: (error: unknown) => void,
  ) {
    const request = begin(kind)
    if (!request) return
    let result: T
    try {
      result = await start()
    } catch (error) {
      if (finish(request)) failure(error)
      return
    }
    if (finish(request)) success(result)
  }
  return {
    state,
    begin,
    finish,
    run,
    cancel: () => state.setState({ operation: null }),
    send: (event: Event) => state.setState(transition(state.getState(), event)),
  }
}
