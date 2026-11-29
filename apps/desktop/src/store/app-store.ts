import { create } from 'zustand'
import type { AppEvent, ConnectResult, ServerSummary } from '../lib/bindings'

type Theme = 'dark' | 'light'

interface AppStore {
  servers: ServerSummary[]
  selectedServerId: string | null
  events: AppEvent[]
  debugOpen: boolean
  connectOpen: boolean
  pickerIntent: 'pick' | 'declined' | 'missing' | null
  connectServer: ServerSummary | null
  reconnectAfterTrust: boolean
  theme: Theme
  hydrate: (servers: ServerSummary[]) => void
  selectServer: (id: string) => void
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
    pickerIntent?: 'pick' | 'declined' | 'missing',
  ) => void
  toggleTheme: () => void
}

export const useAppStore = create<AppStore>((set) => ({
  servers: [],
  selectedServerId: null,
  events: [],
  debugOpen: false,
  connectOpen: false,
  connectServer: null,
  pickerIntent: null,
  reconnectAfterTrust: false,
  theme: 'dark',
  hydrate: (servers) =>
    set((state) => ({
      servers,
      selectedServerId: servers.some((s) => s.id === state.selectedServerId)
        ? state.selectedServerId
        : (servers[0]?.id ?? null),
    })),
  selectServer: (selectedServerId) => set({ selectedServerId }),
  addConnection: (result, address) =>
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
        servers: state.servers.some((s) => s.id === result.serverId)
          ? state.servers.map((s) => (s.id === result.serverId ? { ...s, ...updated } : s))
          : [...state.servers, updated],
        connectOpen: false,
      }
    }),
  applyReconnectResult: ({ serverId, label, status }) =>
    set((state) => ({
      servers: state.servers.map((s) => (s.id === serverId ? { ...s, label, status } : s)),
    })),
  receiveEvent: (incoming) =>
    set((state) => {
      const connectionStatus =
        incoming.event.kind === 'connection' ? incoming.event.status : undefined
      return {
        events: [incoming, ...state.events].slice(0, 100),
        servers: connectionStatus
          ? state.servers.map((server) =>
              server.id === incoming.serverId ? { ...server, status: connectionStatus } : server,
            )
          : state.servers,
      }
    }),
  toggleDebug: () => set((state) => ({ debugOpen: !state.debugOpen })),
  clearEvents: () => set({ events: [] }),
  setConnectOpen: (connectOpen, server, reconnectAfterTrust = false, intent) =>
    set({
      connectOpen,
      connectServer: server ?? null,
      reconnectAfterTrust,
      pickerIntent: intent ?? null,
    }),
  toggleTheme: () => set((state) => ({ theme: state.theme === 'dark' ? 'light' : 'dark' })),
}))
