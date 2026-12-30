import { create } from 'zustand'
import type { ServerView } from '../../lib/generated/ServerView'
import type { ActiveVoiceView } from '../../lib/generated/ActiveVoiceView'
import type { VoiceStatsPayload } from '../../lib/bindings'
import { refreshServers, useAppStore } from '../../store/app-store'
import { revisions as stamps } from '../../lib/view-revisions'
import {
  workspace,
  selectDestination,
  discardWorkspace,
  type Workspace,
} from '../channels/workspace'
import type { Updates } from '../../lib/generated/Updates'
import type { ApiError } from '../../lib/bindings'
import type { VoiceMove } from '../../lib/generated/VoiceMove'
import { serverName } from '../../lib/serverName'
import { getServerView, joinVoice, leaveVoice } from './api'
import { useJoinAudio } from './joinAudio'
import type { ConnectionStatus } from '../../lib/generated/ConnectionStatus'

interface InterruptedCall extends ActiveVoiceView {
  name: string
  user: string
  phase: 'waiting' | 'rejoin'
}

type Seat = Pick<ActiveVoiceView, 'serverId' | 'channelId'>

/** A join, switch or move that waits. The last choice replaces it. */
export interface Joining extends Seat {
  name: string
  /** A moderator chose the room. */
  moved: boolean
  /** The member was in voice, so this ends in one room or outside voice. */
  left: boolean
  /** The voice bar shows it. A quick first join never gets this far. */
  shown: boolean
  slow: boolean
}

/** A failed join as one sentence, for a screen reader and for the message row. */
export const failureSentence = ({ moved, name, reason }: FailedJoin) =>
  `${moved ? `Couldn’t move you to ${name}` : `Couldn’t join ${name}`}. ${reason}`

/** A join that failed. The voice bar offers another try. */
export interface FailedJoin extends Pick<
  Joining,
  'serverId' | 'channelId' | 'name' | 'moved' | 'left'
> {
  reason: string
  retry: () => void
}

/** A device that did not open, or an open microphone that sends nothing or sounds poor. */
type DeviceProblem = 'failed' | 'silent' | 'handsFree'

interface VoiceStore extends Workspace {
  recovery: InterruptedCall | null
  active: ActiveVoiceView | null
  speaking: Record<string, string[]>
  stats: Record<string, VoiceStatsPayload>
  /** A voice action other than a join waits for its answer. */
  busy: boolean
  joining: Joining | null
  failed: FailedJoin | null
  /** The room this app left for another one, while its server still lists the seat. */
  vacated: Seat | null
  /** What a screen reader hears about joining. */
  announcement: string
  error: string
  deviceNotice: string
  /** What the notice reports, which says what ends it. */
  deviceProblem: DeviceProblem | null
  deviceRoute: string
  /** The route text that the member dismissed. */
  routeDismissed: string
}

export const useVoiceStore = create<VoiceStore>((set) => ({
  ...workspace(set),
  active: null,
  recovery: null,
  speaking: {},
  stats: {},
  busy: false,
  joining: null,
  failed: null,
  vacated: null,
  announcement: '',
  error: '',
  deviceNotice: '',
  deviceProblem: null,
  deviceRoute: '',
  routeDismissed: '',
}))

const same = (a: Seat | null, b: Seat | null) =>
  a?.serverId === b?.serverId && a?.channelId === b?.channelId

/** An action ends its join with this when there is nothing to join or to report. */
export const cancelled = { code: 'voice_cancelled' }

/** The join that still waits: voice can be there before its answer is. */
export const waitingJoin = ({ joining, active }: VoiceStore) =>
  joining && !same(joining, active) ? joining : null

/** The room this app is in. A room it is leaving for another does not count. */
export const currentVoice = (s: VoiceStore) => (waitingJoin(s) ? null : s.active)

/** Everyone in voice, without the seat this app left for another room. */
export function seated(view: ServerView, server: string, vacated: Seat | null) {
  if (vacated?.serverId !== server) return view.participants
  return view.participants.filter(
    (p) => p.userId !== view.ownUserId || p.channelId !== vacated.channelId,
  )
}

// Keep unchanged row objects stable when a membership or channel event arrives.
function reuse<T extends { id: string }>(old: T[] | undefined, next: T[]): T[] {
  const previous = new Map(old?.map((item) => [item.id, item]))
  return next.map((item) => {
    const before = previous.get(item.id)
    return before && JSON.stringify(before) === JSON.stringify(item) ? before : item
  })
}
const revisions: Record<string, number> = {}

export function forgetServerView(server: string) {
  revisions[server] = (revisions[server] ?? 0) + 1
  useVoiceStore.setState((s) => discardWorkspace(s, server))
}

function interruptedCall(active: ActiveVoiceView, view: ServerView): InterruptedCall {
  return {
    ...active,
    user: view.ownUserId,
    name: view.channels.find((room) => room.id === active.channelId)?.name ?? 'voice room',
    phase: 'waiting',
  }
}

export function voiceConnectionChanged(server: string, status: ConnectionStatus['kind']) {
  revisions[server] = (revisions[server] ?? 0) + 1
  const { active, views, recovery } = useVoiceStore.getState()
  if (status === 'reconnecting' || status === 'restoring') {
    const view = views[server]
    if (!recovery && active?.serverId === server && view) {
      useVoiceStore.setState({
        recovery: interruptedCall(active, view),
        speaking: { ...useVoiceStore.getState().speaking, [server]: [] },
      })
    }
  } else if (status !== 'connected') {
    forgetServerView(server)
    if (recovery?.serverId === server) useVoiceStore.setState({ recovery: null })
  }
}

function reconcileRecovery(recovery: InterruptedCall | null, server: string, view: ServerView) {
  const status = useAppStore.getState().servers.find((s) => s.id === server)?.status.kind
  if (!recovery) {
    if (
      (status === 'restoring' || status === 'reconnecting') &&
      view.activeVoice?.serverId === server
    )
      return interruptedCall(view.activeVoice, view)
    return null
  }
  if (view.activeVoice && view.activeVoice.serverId !== recovery.serverId) return null
  if (server !== recovery.serverId) return recovery
  if (view.ownUserId !== recovery.user) return null
  if (status !== 'connected') return recovery
  if (view.activeVoice?.ready) return null
  if (!view.activeVoice && recovery.phase !== 'rejoin')
    return { ...recovery, phase: 'rejoin' as const }
  return recovery
}

/** The seat is gone once its server has caught up. Another device may take it later. */
function stillListed(vacated: Seat | null, server: string, view: ServerView) {
  if (vacated?.serverId !== server) return vacated
  return seated(view, server, vacated).length < view.participants.length ? vacated : null
}

export async function refreshVoice(server: string) {
  const revision = (revisions[server] ?? 0) + 1
  revisions[server] = revision
  const previous = useVoiceStore.getState().views[server]
  try {
    const snapshot = await getServerView(server)
    if (revisions[server] !== revision) return
    // The shell samples the active call before projecting the server and
    // it can belong to another session. Only its own server owns that update.
    const view =
      snapshot.stamp && snapshot.activeVoice && snapshot.activeVoice.serverId !== server
        ? { ...snapshot, activeVoice: null }
        : snapshot
    if (!stamps.accept(server, view.stamp)) {
      // A change while the initial view was loading has no mounted rows to patch.
      if (view.stamp && stamps.scoped(server) && !useVoiceStore.getState().views[server])
        scheduleVoiceRefresh(server)
      return
    }
    if (view.activeVoice?.stamp && !stamps.accept(server, view.activeVoice.stamp)) {
      scheduleVoiceRefresh(server)
      return
    }
    const selection = selectDestination(useVoiceStore.getState(), server, view)
    useVoiceStore.setState((s) => ({
      active:
        view.stamp && view.activeVoice?.serverId !== server && s.active?.serverId !== server
          ? s.active
          : view.activeVoice,
      recovery: reconcileRecovery(s.recovery, server, view),
      vacated: stillListed(s.vacated, server, view),
      ...selection,
      views: {
        ...s.views,
        [server]: {
          ...view,
          channels: reuse(s.views[server]?.channels, view.channels),
          members: reuse(s.views[server]?.members, view.members),
        },
      },
    }))
  } catch (error) {
    // A newer successful scoped read supersedes an older failed full read.
    if (revisions[server] !== revision || useVoiceStore.getState().views[server] !== previous)
      return
    // The shell ends a voice session before it drops the server's client, so
    // only `disconnected` means the session is gone. Any other failure keeps
    // the dock (mute, leave, stop sharing) while the native session runs.
    const status = useAppStore.getState().servers.find((s) => s.id === server)?.status.kind
    if (status === 'reconnecting' || status === 'restoring') return
    const gone = (error as Partial<ApiError> | null)?.code === 'disconnected'
    forgetServerView(server)
    if (gone && useVoiceStore.getState().active?.serverId === server)
      useVoiceStore.setState({ active: null })
  }
}
const timers = new Map<string, ReturnType<typeof setTimeout>>()
export function revokeConversation(server: string, channel: string) {
  const view = useVoiceStore.getState().views[server]
  if (!view) return
  const next = {
    ...view,
    channels: view.channels.filter((row) => row.id !== channel),
    directMessages: view.directMessages.filter((row) => row.id !== channel),
  }
  useVoiceStore.setState((s) => ({
    views: { ...s.views, [server]: next },
    ...selectDestination(s, server, next),
  }))
}

export function applyViewUpdates(server: string, { stamp, data }: Updates) {
  const state = useVoiceStore.getState()
  const before = state.views[server]
  let view = before
  let active = state.active
  // Apply the channel list before counts when a single commit updates both.
  const tree = data.find((item) => item.kind === 'channels')
  if (view && tree)
    view = {
      ...view,
      channels: reuse(view.channels, tree.channels),
      directMessages: tree.dms,
      moreDirectMessages: tree.more,
      olderDmUnread: tree.olderDmUnread,
    }
  for (const part of data) {
    if (part.kind === 'call') {
      if (part.active || active?.serverId === server) active = part.active
      if (view) view = { ...view, participants: part.participants, activeVoice: part.active }
    }
    if (!view) continue
    if (part.kind === 'permissions') {
      // The bridge omits optional false flags. Clear any old grants.
      view = {
        ...view,
        canCreateEmoji: false,
        canCreateChannels: false,
        canManageEmoji: false,
        ...part.rights,
      }
    } else if (part.kind === 'members') {
      view = {
        ...view,
        members: reuse(view.members, part.members),
        ownIdentity: part.identity ?? undefined,
      }
    } else if (part.kind === 'unread') {
      const badges = new Map(part.badges.map((row) => [row.id, row]))
      view = {
        ...view,
        channels: view.channels.map((row) => {
          const badge = badges.get(row.id)
          return !badge || (row.unread === badge.unread && row.mentions === badge.mentions)
            ? row
            : { ...row, unread: badge.unread, mentions: badge.mentions }
        }),
        directMessages: view.directMessages.map((row) => {
          const badge = badges.get(row.id)
          return badge ? { ...row, ...badge } : row
        }),
        appChats: part.appChats,
      }
    }
  }
  if (!view || view.ownUserId !== stamp.accountId) {
    if (active !== state.active) useVoiceStore.setState({ active })
    return
  }
  if (view === before && !data.some((p) => p.kind === 'status')) return
  useVoiceStore.setState({
    active,
    recovery: reconcileRecovery(state.recovery, server, view),
    vacated: stillListed(state.vacated, server, view),
    ...(tree && selectDestination(state, server, view)),
    views: { ...state.views, [server]: view },
  })
}

export function scheduleVoiceRefresh(server: string) {
  if (timers.has(server)) return
  timers.set(
    server,
    setTimeout(() => {
      timers.delete(server)
      void refreshVoice(server)
    }, 60),
  )
}
/** Shows an error in the voice bar, in place of the one before it. */
export const showVoiceError = (error: string) => useVoiceStore.setState({ error, failed: null })

/** Says which device stands in or is missing. A new text shows even if the last one was closed. */
export const deviceRouteChanged = (deviceRoute: string) =>
  useVoiceStore.setState((s) => ({
    deviceRoute,
    routeDismissed: deviceRoute === s.routeDismissed ? deviceRoute : '',
  }))

/** Reports a problem with a device in place of the one before it, or ends it. */
export const showDeviceNotice = (deviceProblem: DeviceProblem | null = null, deviceNotice = '') =>
  useVoiceStore.setState({ deviceNotice, deviceProblem })

// The microphone closes with voice, and what it sounded like no longer matters.
// Between two rooms a join waits, and the next microphone speaks for itself.
useVoiceStore.subscribe((now, before) => {
  const problem = now.deviceProblem
  if (now.active || now.joining || !(before.active || before.joining)) return
  if (problem === 'silent' || problem === 'handsFree') showDeviceNotice()
})

/** Closes the message that shows, which is the latest error or the notice. */
export function dismissVoiceMessage() {
  useVoiceStore.setState((s) =>
    s.error || s.failed
      ? { error: '', failed: null }
      : s.deviceNotice
        ? { deviceNotice: '', deviceProblem: null }
        : { routeDismissed: s.deviceRoute },
  )
}

/** Why a voice action failed, as a sentence. */
export function voiceReason(failure: unknown, serverId?: string) {
  const { code, message = '' } = (failure ?? {}) as Partial<ApiError>
  const server = useAppStore.getState().servers.find((s) => s.id === serverId)
  // The server refuses for many reasons, and only these name a permission.
  if (code === 'server_2' && message.startsWith('missing '))
    return 'You don’t have permission. Your roles or channel permissions may have changed.'
  if (code === 'server_2' && message === 'voice channel is full') return 'The room is full.'
  if (code === 'disconnected') return 'The server is disconnected. Reconnect before trying again.'
  if (code === 'timeout')
    return `${server ? serverName(server) : 'The server'} didn’t answer in time.`
  const text = message.replace(/^voice: /, '').trim()
  if (!text) return 'Please try again.'
  return text.charAt(0).toUpperCase() + text.slice(1) + (/[.!?…]$/.test(text) ? '' : '.')
}

// Older hosts have no scoped notifications for local playback controls.
async function readUnscoped() {
  const { servers } = useAppStore.getState()
  if (servers.some((s) => stamps.scoped(s.id))) return
  await Promise.all(servers.map((s) => refreshVoice(s.id)))
  await refreshServers().catch(() => {})
}

/**
 * Runs one voice action at a time, and never while a join waits unless the
 * action may end that join. `failed` says what could not be done, or turns the
 * failure into the whole message.
 */
export async function runVoice(
  action: () => Promise<void>,
  failed: string | ((failure: Partial<ApiError>) => string),
  { server, whileJoining = false }: { server?: string; whileJoining?: boolean } = {},
) {
  const { busy, joining, active } = useVoiceStore.getState()
  if (busy || (joining && !same(joining, active) && !whileJoining)) return
  useVoiceStore.setState({ busy: true, error: '', failed: null })
  try {
    await action()
  } catch (error) {
    const failure = (error ?? {}) as Partial<ApiError>
    showVoiceError(
      typeof failed === 'string'
        ? `${failed}. ${voiceReason(failure, server ?? active?.serverId)}`
        : failed(failure),
    )
  } finally {
    await readUnscoped()
    useVoiceStore.setState({ busy: false })
  }
}

// Each join gets the next number. An answer to an older one changes nothing.
let attempt = 0
let joinTimers: ReturnType<typeof setTimeout>[] = []

function wait(seat: Seat, moved: boolean, known?: string) {
  const id = ++attempt
  const before = useVoiceStore.getState()
  const name =
    before.views[seat.serverId]?.channels.find((c) => c.id === seat.channelId)?.name ??
    known ??
    'Voice'
  const left = moved || !!before.active || !!before.joining?.left
  const { active } = before
  useVoiceStore.setState({
    joining: {
      serverId: seat.serverId,
      channelId: seat.channelId,
      name,
      moved,
      left,
      // A bar that is open already changes at once.
      shown: left || !!(before.recovery || before.failed || before.joining?.shown),
      slow: false,
    },
    vacated: active ? { serverId: active.serverId, channelId: active.channelId } : before.vacated,
    recovery: null,
    failed: null,
    error: '',
    announcement: moved ? `A moderator moved you to ${name}. Joining.` : `Joining ${name}`,
  })
  const later = (ms: number, change: Partial<Joining>, announcement?: string) =>
    setTimeout(
      () =>
        useVoiceStore.setState((s) =>
          s.joining
            ? {
                joining: { ...s.joining, ...change },
                ...(announcement && { announcement }),
              }
            : s,
        ),
      ms,
    )
  joinTimers.forEach(clearTimeout)
  joinTimers = [
    later(500, { shown: true }),
    later(
      4000,
      { slow: true },
      `This is taking longer than usual. ${left ? 'Leave voice' : 'Cancel'} is in the voice bar.`,
    ),
  ]
  return () => attempt === id
}

function stopWaiting(change: Partial<VoiceStore> = {}) {
  attempt++
  joinTimers.forEach(clearTimeout)
  useVoiceStore.setState({ joining: null, announcement: '', ...change })
}

function joinFailed(error: unknown, retry: () => void) {
  const { joining } = useVoiceStore.getState()
  const failure = error as Partial<ApiError> | null
  // Leaving from the tray or losing the server's session ends a join too.
  if (!joining || failure?.code === cancelled.code) return stopWaiting()
  const { serverId, channelId, name, moved, left } = joining
  const reason = voiceReason(failure, serverId)
  const { active, vacated } = useVoiceStore.getState()
  stopWaiting({
    error: '',
    // A refusal can come before voice leaves the old room.
    vacated: same(active, vacated) ? null : vacated,
    failed: { serverId, channelId, name, moved, left, reason, retry },
  })
}

/** Voice reaches the window apart from the answer, a moment before or after it. */
function arrived(seat: Seat) {
  return new Promise<void>((resolve) => {
    const done = () => {
      clearTimeout(timer)
      stop()
      resolve()
    }
    const timer = setTimeout(done, 500)
    const stop = useVoiceStore.subscribe((s) => same(s.active, seat) && done())
    if (same(useVoiceStore.getState().active, seat)) done()
  })
}

let leaving: Promise<unknown> | null = null

/**
 * Joins a room, also while another join waits: the last choice wins. `action`
 * replaces the join itself and must stop once `live` is false. The shell takes
 * such a join only while no other one waits, so a waiting one ends first.
 * `keepPage` leaves the open page and its draft alone.
 */
export async function joinRoom(
  seat: Seat,
  options: {
    action?: (live: () => boolean) => Promise<void>
    audio?: { muted: boolean; deafened: boolean }
    /** The room's name while its server is not connected. */
    name?: string
    keepPage?: boolean
  } = {},
) {
  const { busy, joining } = useVoiceStore.getState()
  if (busy || (joining && same(joining, seat))) return
  const { audio, keepPage } = options
  if (options.action && joining) {
    const left = leaveVoice().catch(() => {})
    leaving = left
    void left.then(() => {
      if (leaving === left) leaving = null
    })
  }
  const live = wait(seat, false, options.name)
  try {
    // A leave that was asked for first must not end this join.
    if (leaving) await leaving
    if (!live()) return
    if (options.action) await options.action(live)
    else if (audio)
      await joinVoice(seat.serverId, seat.channelId, {
        muted: audio.muted,
        deafened: audio.deafened,
      })
    else await joinVoice(seat.serverId, seat.channelId)
    await readUnscoped()
    if (!live()) return
    await arrived(seat)
    if (!live()) return
    stopWaiting({ vacated: null })
    const state = useVoiceStore.getState()
    if (!keepPage && state.views[seat.serverId]?.channels.some((c) => c.id === seat.channelId))
      state.select(seat.serverId, seat.channelId)
  } catch (error) {
    await readUnscoped()
    if (live()) joinFailed(error, () => void joinRoom(seat, { ...options, keepPage: true }))
  }
}

/** Voice follows a moderator's move by itself. The window only shows it. */
export function voiceMoved({ serverId, channelId, ended, error }: VoiceMove) {
  const seat = { serverId, channelId }
  const state = useVoiceStore.getState()
  const { joining } = state
  if (!ended) {
    // The shell starts no move beside a join, so this one began before the
    // join was pressed. The join is the later choice and ends it.
    if (joining && !joining.moved && waitingJoin(state)) return
    return void wait(seat, true)
  }
  // Leaving, or a room chosen meanwhile, counts for more than the move.
  if (!joining?.moved || !same(joining, seat)) return
  if (error) {
    // Following a move mutes the member, so another try does too.
    const audio = { muted: true, deafened: useJoinAudio.getState().deafened }
    joinFailed(error, () => void joinRoom(seat, { audio, keepPage: true }))
  } else {
    const id = attempt
    void arrived(seat).then(() => {
      if (attempt === id) stopWaiting({ vacated: null })
    })
  }
}

/** Leaves voice at once, also while a join or another action waits for its server. */
export async function leaveRoom() {
  const { busy, joining, recovery } = useVoiceStore.getState()
  if (joining) stopWaiting({ active: null, announcement: 'Cancelled. You’re not in voice.' })
  const failed = 'Couldn’t leave voice'
  const leave = async () => {
    try {
      const left = leaveVoice()
      leaving = left.catch(() => {})
      await left
    } finally {
      leaving = null
      if (recovery && recovery === useVoiceStore.getState().recovery)
        useVoiceStore.setState({ recovery: null })
    }
  }
  // After Cancel the next join is free to start. It waits for this by itself.
  if (!busy && !joining) return runVoice(leave, failed)
  await leave().catch((error: unknown) => showVoiceError(`${failed}. ${voiceReason(error)}`))
  await readUnscoped()
}

/** Disconnects from a server, which ends a join there. A join elsewhere goes on. */
export async function disconnectFrom(server: string, disconnect: () => Promise<void>) {
  const { busy, joining } = useVoiceStore.getState()
  if (busy) return
  if (joining?.serverId === server) stopWaiting({ announcement: 'Cancelled. You’re not in voice.' })
  const summary = useAppStore.getState().servers.find((s) => s.id === server)
  const name = summary ? serverName(summary) : 'the server'
  await runVoice(disconnect, `Couldn’t disconnect from ${name}`, { server, whileJoining: true })
}
