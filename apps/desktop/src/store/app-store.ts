import { create } from 'zustand'
import { reconcileStartup } from '../features/startup/preference'
import { getSnapshot } from '../lib/api'
import type { LocalProfile } from '../lib/generated/LocalProfile'
import type { StatsReview } from '../lib/generated/StatsReview'
import type { AppEvent, AppSnapshot, ConnectResult, ServerSummary } from '../lib/bindings'
import { revisions } from '../lib/view-revisions'

/** A member's half-year review or year in review. */
export type OpenReview = {
  profile: LocalProfile
  review: StatsReview
  /** The half-year review of the same year, if there was one. */
  half?: StatsReview | null
}

interface AppStore {
  servers: ServerSummary[]
  selectedServerId: string | null
  /** Your stats is open in place of Home. */
  statsOpen: boolean
  /** Where Your stats opens, other than on the latest month. */
  statsAt: { profileId: string; period: string } | null
  /** A review is open, on top of Home or Your stats. */
  review: OpenReview | null
  events: AppEvent[]
  debugOpen: boolean
  connectOpen: boolean
  pickerIntent: 'join' | 'pick' | 'declined' | 'missing' | null
  connectServer: ServerSummary | null
  reconnectAfterTrust: boolean
  selectServer: (id: string | null) => void
  openStats: () => void
  openReview: (review: OpenReview) => void
  /** Back to where it was opened, or to its year in Your stats. */
  closeReview: (toStats?: boolean) => void
  addConnection: (
    result: ConnectResult,
    address: { host: string; port: number; httpsPort: number },
  ) => void
  applyReconnectResult: (result: ConnectResult) => void
  receiveEvent: (event: AppEvent) => void
  toggleDebug: () => void
  clearEvents: () => void
  setConnectOpen: (
    open: boolean,
    server?: ServerSummary,
    reconnectAfterTrust?: boolean,
    pickerIntent?: 'join' | 'pick' | 'declined' | 'missing',
  ) => void
}

// A completed local action supersedes a slow read immediately. Its callers
// (including startup) need the replacement's outcome even if it finishes first.
type DirectoryRead = { dirty: boolean; supersededBy?: Promise<void> }
let pending: DirectoryRead | undefined

export function refreshServers(): Promise<void> {
  const read: DirectoryRead = { dirty: false }
  const request = getSnapshot().then(
    (snapshot) => finish(snapshot),
    (error) => finish(undefined, error),
  )
  if (pending) pending.supersededBy = request
  pending = read
  return request

  function finish(snapshot?: AppSnapshot, error?: unknown) {
    if (read.supersededBy) return read.supersededBy
    pending = undefined
    if (read.dirty || (snapshot && !revisions.install(snapshot))) return refreshServers()
    if (!snapshot) throw error
    const { servers } = snapshot
    reconcileStartup(servers)
    useAppStore.setState((state) => ({
      servers,
      // Home is a destination. A snapshot must never switch the user away from it.
      selectedServerId: servers.some((s) => s.id === state.selectedServerId)
        ? state.selectedServerId
        : (!state.servers.length || state.selectedServerId !== null) &&
            servers[0]?.status.kind === 'connected'
          ? servers[0].id
          : null,
    }))
  }
}

export function serversChanged() {
  // A burst of events needs just one fresh read after the current one returns.
  if (pending) pending.dirty = true
  else void refreshServers().catch(() => {})
}

export const useAppStore = create<AppStore>((set) => ({
  servers: [],
  selectedServerId: null,
  statsOpen: false,
  statsAt: null,
  review: null,
  events: [],
  debugOpen: false,
  connectOpen: false,
  connectServer: null,
  pickerIntent: null,
  reconnectAfterTrust: false,
  selectServer: (selectedServerId) => set({ selectedServerId, statsOpen: false, review: null }),
  openStats: () => set({ selectedServerId: null, statsOpen: true, statsAt: null }),
  openReview: (review) => set({ review }),
  closeReview: (toStats = false) =>
    set(({ review, statsOpen }) => ({
      review: null,
      statsOpen: statsOpen || toStats,
      statsAt: review && {
        profileId: review.profile.id,
        period: review.review.lastMonth.slice(0, 4),
      },
    })),
  addConnection: (result, address) => {
    set((state) => {
      const updated = {
        id: result.serverId,
        label: result.label,
        ...address,
        unread: 0,
        status: result.status,
      }
      return {
        selectedServerId: result.serverId,
        statsOpen: false,
        review: null,
        servers: state.servers.some((s) => s.id === result.serverId)
          ? state.servers.map((s) => (s.id === result.serverId ? { ...s, ...updated } : s))
          : [...state.servers, updated],
        connectOpen: false,
      }
    })
    void refreshServers().catch(() => {})
  },
  applyReconnectResult: ({ serverId, label, status }) => {
    if (pending) pending.dirty = true
    set((state) => ({
      servers: state.servers.map((s) => (s.id === serverId ? { ...s, label, status } : s)),
    }))
  },
  receiveEvent: (incoming) => {
    const scoped = revisions.scoped(incoming.serverId)
    set((state) => {
      const connectionStatus =
        !scoped && incoming.event.kind === 'connection' ? incoming.event.status : undefined
      return {
        events: [incoming, ...state.events].slice(0, 100),
        servers: connectionStatus
          ? state.servers.map((server) =>
              server.id === incoming.serverId ? { ...server, status: connectionStatus } : server,
            )
          : state.servers,
      }
    })
    if (
      !scoped &&
      [
        'connection',
        'readStatesChanged',
        'messagesChanged',
        'resynced',
        'serverSettingsChanged',
      ].includes(incoming.event.kind)
    )
      serversChanged()
  },
  toggleDebug: () => set((state) => ({ debugOpen: !state.debugOpen })),
  clearEvents: () => set({ events: [] }),
  setConnectOpen: (connectOpen, server, reconnectAfterTrust = false, intent) =>
    set({
      connectOpen,
      connectServer: server ?? null,
      reconnectAfterTrust,
      pickerIntent: intent ?? null,
    }),
}))
