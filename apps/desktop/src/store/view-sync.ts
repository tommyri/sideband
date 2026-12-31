import type { ViewEvent } from '../lib/generated/ViewEvent'
import type { Updates } from '../lib/generated/Updates'
import type { ViewData } from '../lib/generated/ViewData'
import { invokeBridge } from '../lib/tauri'
import { conversationChanged, revisions } from '../lib/view-revisions'
import {
  applyViewUpdates,
  forgetServerView,
  refreshVoice,
  revokeConversation,
  scheduleVoiceRefresh,
  useVoiceStore,
  voiceConnectionChanged,
} from '../features/voice/store'
import { serversChanged, useAppStore } from './app-store'

type Part = ViewData['kind']
type Pending = { dirty: Set<Part> }
const requests = new Map<string, Pending>()

function forget(server: string) {
  requests.delete(server)
  conversationChanged(server, undefined, true)
  forgetServerView(server)
  const state = useVoiceStore.getState()
  if (state.active?.serverId === server) useVoiceStore.setState({ active: null })
  if (state.recovery?.serverId === server) useVoiceStore.setState({ recovery: null })
}

// The directory is authoritative for replacement, including a new client at
// the same address that never sent its own Welcome event to this listener.
export function watchSessions() {
  return useAppStore.subscribe((next, before) => {
    if (next.servers === before.servers) return
    for (const previous of before.servers) {
      const server = previous.id
      const current = next.servers.find((s) => s.id === server)
      if (!previous.stamp) {
        // Local connect results can mount the workspace before its first
        // stamped directory reply arrives.
        if (
          current?.stamp &&
          next.selectedServerId === server &&
          !useVoiceStore.getState().views[server]
        )
          scheduleVoiceRefresh(server)
        continue
      }
      if (!current?.stamp || current.stamp.accountId !== previous.stamp.accountId) {
        forget(server)
      }
      if (current && previous.status.kind !== current.status.kind)
        voiceConnectionChanged(server, current.status.kind)
      if (current?.stamp && current.stamp.generation !== previous.stamp.generation) {
        requests.delete(server)
        if (current.stamp.accountId && current.status.kind !== 'disconnected') {
          conversationChanged(server)
          scheduleVoiceRefresh(server)
        }
      }
    }
  })
}

export function recoverViews(server: string) {
  requests.delete(server)
  serversChanged()
  conversationChanged(server)
  scheduleVoiceRefresh(server)
}

function schedule(server: string, kind: Part) {
  let request = requests.get(server)
  if (!request) {
    const batch: Pending = { dirty: new Set() }
    requests.set(server, batch)
    queueMicrotask(() => void drain(server, batch))
    request = batch
  }
  request.dirty.add(kind)
}

async function drain(server: string, request: Pending) {
  try {
    while (requests.get(server) === request && request.dirty.size) {
      const keys = Array.from(request.dirty, (kind) => ({ kind }))
      request.dirty.clear()
      const reply = await invokeBridge<Updates>('get_view_updates', { serverId: server, keys })
      if (requests.get(server) !== request) return
      const call = reply.data.find((d) => d.kind === 'call')
      if (
        !revisions.accept(server, reply.stamp) ||
        (call?.active && !revisions.accept(server, call.active.stamp))
      ) {
        // An intervening invalidation superseded one part of this batch.
        // Re-request its other parts too, without starting a parallel read.
        if (!request.dirty.size) return recoverViews(server)
        for (const { kind } of keys) request.dirty.add(kind)
        continue
      }
      const unread = reply.data.find((part) => part.kind === 'unread')
      const status = reply.data.find((part) => part.kind === 'status')
      if (unread || status) {
        useAppStore.setState((state) => ({
          servers: state.servers.map((s) =>
            s.id === server
              ? {
                  ...s,
                  status: status?.status ?? s.status,
                  unread: unread?.total ?? s.unread,
                  otherUnread: unread ? unread.other : s.otherUnread,
                  label: status?.appearance?.name ?? s.label,
                  appearance: status ? status.appearance : s.appearance,
                }
              : s,
          ),
        }))
      }
      applyViewUpdates(server, reply)
      if (call?.active && !useVoiceStore.getState().views[server]) await refreshVoice(server)
    }
  } catch {
    if (requests.get(server) === request) recoverViews(server)
  } finally {
    if (requests.get(server) === request) requests.delete(server)
  }
}

export function receiveViewEvent(event: ViewEvent) {
  if (event.kind === 'directory') {
    if (revisions.directoryChanged(event.revision)) serversChanged()
    return
  }
  const { stamp } = event
  const server = stamp.serverId
  const result = revisions.event(stamp)
  if (result === 'ignore') return
  for (const { key } of stamp.views) {
    if (key.kind === 'revoked') {
      conversationChanged(server, key.channel, true)
      revokeConversation(server, key.channel)
    }
  }
  if (result === 'recover') {
    const current = useVoiceStore.getState().views[server]
    if (current && current.ownUserId !== stamp.accountId) forget(server)
    recoverViews(server)
    return
  }
  const permissions = stamp.views.some(({ key }) => key.kind === 'permissions')
  if (permissions) conversationChanged(server)
  for (const { key } of stamp.views) {
    switch (key.kind) {
      case 'conversation':
        if (!permissions) conversationChanged(server, key.channel)
        break
      case 'members':
      case 'channels':
      case 'permissions':
        if (useVoiceStore.getState().views[server]) schedule(server, key.kind)
        break
      case 'status':
      case 'unread':
      case 'call':
        schedule(server, key.kind)
        break
    }
  }
}
