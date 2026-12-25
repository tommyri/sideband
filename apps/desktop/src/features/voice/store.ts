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
import { getServerView } from './api'
import type { ConnectionStatus } from '../../lib/generated/ConnectionStatus'

interface InterruptedCall extends ActiveVoiceView {
  name: string
  user: string
  phase: 'waiting' | 'rejoin'
}

interface VoiceStore extends Workspace {
  recovery: InterruptedCall | null
  active: ActiveVoiceView | null
  speaking: Record<string, string[]>
  stats: Record<string, VoiceStatsPayload>
  busy: boolean
  joining: Pick<ActiveVoiceView, 'serverId' | 'channelId'> | null
  error: string
  deviceNotice: string
  /** The notice reports a stream that did not open, so reopening it ends it. */
  deviceFailed: boolean
  deviceRoute: string
}

export const useVoiceStore = create<VoiceStore>((set) => ({
  ...workspace(set),
  active: null,
  recovery: null,
  speaking: {},
  stats: {},
  busy: false,
  joining: null,
  error: '',
  deviceNotice: '',
  deviceFailed: false,
  deviceRoute: '',
}))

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
/**
 * Leaves voice at once, also while another action waits for its server. That
 * action still ends by itself and reports its own result.
 */
export async function leaveNow(leave: () => Promise<void>) {
  if (!useVoiceStore.getState().busy) return runVoice(leave)
  await leave().catch((error: Partial<ApiError> | undefined) =>
    useVoiceStore.setState({
      error: error?.message ?? 'The voice action failed. Please try again.',
    }),
  )
}
/**
 * Runs one voice action at a time and shows its failure in the dock.
 * `explain` turns a failure into the whole message, for actions whose server
 * reasons are worth showing (moving a member).
 */
export async function runVoice(
  action: () => Promise<void>,
  joining: VoiceStore['joining'] = null,
  explain?: (failure: Partial<ApiError>) => string,
) {
  if (useVoiceStore.getState().busy) return
  useVoiceStore.setState({ busy: true, joining, error: '' })
  try {
    await action()
    // A retry from the dock restores audio without interrupting the page
    // or draft the member kept open during the outage.
    if (joining && !('phase' in joining)) {
      const { serverId, channelId } = joining
      const state = useVoiceStore.getState()
      if (state.views[serverId]?.channels.some((c) => c.id === channelId))
        state.select(serverId, channelId)
    }
  } catch (error) {
    const failure = (error ?? {}) as Partial<ApiError>
    // The member left or chose another room while this was waiting.
    if (failure.code === 'voice_cancelled') return
    const reason =
      failure.code === 'server_2' && failure.message === 'voice channel is full'
        ? 'The room is full.'
        : failure.code === 'server_2'
          ? 'You do not have permission for that action. Your roles or channel permissions may have changed.'
          : failure.code === 'disconnected'
            ? 'The server is disconnected. Reconnect before trying again.'
            : (failure.message ?? 'The voice action failed. Please try again.')
    const room =
      joining &&
      useVoiceStore
        .getState()
        .views[joining.serverId]?.channels.find((c) => c.id === joining.channelId)
    useVoiceStore.setState({
      error: explain ? explain(failure) : room ? `Could not join ${room.name}. ${reason}` : reason,
    })
  } finally {
    // Older hosts have no scoped notifications for local playback controls.
    const servers = useAppStore.getState().servers
    if (!servers.some((s) => stamps.scoped(s.id))) {
      await Promise.all(servers.map((s) => refreshVoice(s.id)))
      await refreshServers().catch(() => {})
    }
    useVoiceStore.setState({ busy: false, joining: null })
  }
}
