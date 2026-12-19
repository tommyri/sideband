import {
  passwordProblem,
  type PasswordInput,
  type PasswordProblem,
} from '../onboarding/serverPassword'
import { create } from 'zustand'
import { disconnect } from '../../lib/api'
import type { ApiError, ServerSummary } from '../../lib/bindings'
import { useAppStore } from '../../store/app-store'
import { reconnect } from '../onboarding/reconnect'
import { friendlyError } from '../onboarding/validation'
import { connectionReason, type Reason } from '../onboarding/connectionFailure'
import { membership, sameTarget, useStartupPreference, type StartupTarget } from './preference'

import { serverStop, type ServerStop } from '../onboarding/server-check'

type Phase =
  | { kind: 'connecting'; attempt: string }
  | { kind: 'cancelled' | 'locked' }
  | { kind: 'trouble'; reason: Reason }
  | { kind: 'verify' | 'stopped'; reason: ServerStop }
  | { kind: 'password'; problem: PasswordProblem }
  | { kind: 'failure'; message: string }

export type Launch = {
  target: StartupTarget
  name: string
  phase: Phase
}

export const useLaunch = create<{ started: boolean; current: Launch | null }>(() => ({
  started: false,
  current: null,
}))

function failure(reason: unknown, typed: boolean): Phase {
  const error = reason as Partial<ApiError> | null
  const problem = passwordProblem(error?.code, typed)
  if (problem) return { kind: 'password', problem }
  const stop = serverStop(error)
  if (stop) return { kind: 'verify', reason: stop }
  if (error?.code === 'profile_locked') return { kind: 'locked' }
  const issue = connectionReason(error?.code)
  return issue
    ? { kind: 'trouble', reason: issue }
    : { kind: 'failure', message: friendlyError(reason) }
}

// The native command validates the same membership again under the sign-in
// lock. A synced server default is deliberately irrelevant to this choice.
export async function launch(server: ServerSummary, password?: PasswordInput) {
  const app = useAppStore.getState()
  const { preferred } = useStartupPreference.getState()
  if (
    !preferred ||
    app.connectOpen ||
    server.id !== app.selectedServerId ||
    useLaunch.getState().current?.phase.kind === 'connecting'
  )
    return
  const member = membership(server, preferred)
  if (!member) return
  const attempt = crypto.randomUUID()
  const current: Launch = {
    target: preferred,
    name: member.name,
    phase: { kind: 'connecting', attempt },
  }
  useLaunch.setState({ current })
  try {
    const result = await reconnect(
      server,
      {
        profileId: preferred.profileId,
        userId: preferred.userId,
        attempt,
      },
      password,
    )
    if (useLaunch.getState().current !== current) return
    app.applyReconnectResult(result)
    useLaunch.setState({ current: null })
  } catch (error) {
    if (useLaunch.getState().current === current)
      useLaunch.setState({ current: { ...current, phase: failure(error, !!password) } })
  }
}

export function stopLaunch(showCancelled = false) {
  const { current } = useLaunch.getState()
  useLaunch.setState({
    started: true,
    current: showCancelled && current ? { ...current, phase: { kind: 'cancelled' } } : null,
  })
  if (current?.phase.kind === 'connecting') {
    // Cancel only this native request, even if a new session now uses its address.
    void disconnect(current.target.serverId, current.phase.attempt).catch(() => {})
  }
}

export function watchLaunch() {
  const unwatch = useAppStore.subscribe((next, previous) => {
    const { current } = useLaunch.getState()
    const incoming = next.events !== previous.events && next.events[0]
    if (
      (next.connectOpen && !previous.connectOpen) ||
      (next.selectedServerId !== previous.selectedServerId &&
        (previous.selectedServerId !== null || previous.servers === next.servers)) ||
      (current?.phase.kind === 'connecting' &&
        incoming &&
        incoming.serverId === current.target.serverId &&
        (incoming.event.kind === 'removed' ||
          (incoming.event.kind === 'connection' && incoming.event.status.kind === 'disconnected')))
    ) {
      stopLaunch()
    }
  })
  const unwatchChoice = useStartupPreference.subscribe(({ preferred }) => {
    const { current } = useLaunch.getState()
    if (current && !sameTarget(preferred, current.target)) stopLaunch()
  })
  return () => {
    unwatch()
    unwatchChoice()
    if (useLaunch.getState().current) stopLaunch()
  }
}

// Only main-window startup calls this, after installing the initial directory.
// Opening the tray window or changing a preference never schedules a new login.
export function openOnLaunch() {
  const app = useAppStore.getState()
  if (useLaunch.getState().started || app.connectOpen) return
  useLaunch.setState({ started: true })
  if (!app.servers.length) {
    app.setConnectOpen(true)
    return
  }
  const { preferred } = useStartupPreference.getState()
  if (!preferred || app.servers.some((s) => !['failed', 'disconnected'].includes(s.status.kind)))
    return
  const server = app.servers.find((s) => membership(s, preferred))
  if (!server) return
  app.selectServer(server.id)
  void launch(server)
}
