import type { StoreApi } from 'zustand'
import { loadDmPage } from '../../lib/api'
import type { ServerView } from '../../lib/generated/ServerView'
import { revisions } from '../../lib/view-revisions'
import { hasDestination, lastConversation, workspaceDestination } from './destination'

// This slice is committed with the corresponding server view. Selecting a DM
// or paging a remembered conversation never joins, leaves or moves a call.
export interface Workspace {
  views: Record<string, ServerView>
  selected: Record<string, string>
  // A message link may arrive before the first channel list. Only a matching
  // room with roomChat permission can use this transient selection.
  roomChat: Record<string, string | undefined>
  select: (server: string, channel: string, mode?: 'chat') => void
}

const requested = new Map<string, { id: string; user: string }>()

export function workspace(set: StoreApi<Workspace>['setState']): Workspace {
  return {
    views: {},
    selected: {},
    roomChat: {},
    select: (server, channel, mode) =>
      set((s) => {
        const view = s.views[server]
        if (view && channel && !hasDestination(view, channel))
          requested.set(server, { id: channel, user: view.ownUserId })
        else requested.delete(server)
        return selection(s, server, view, channel, mode === 'chat')
      }),
  }
}

function selection(
  state: Workspace,
  server: string,
  view: ServerView | undefined,
  channel: string,
  chat: boolean,
) {
  const room =
    chat && (!view || view.channels.some((c) => c.id === channel && c.roomChat))
      ? channel
      : undefined
  return {
    selected:
      state.selected[server] === channel
        ? state.selected
        : { ...state.selected, [server]: channel },
    roomChat:
      state.roomChat[server] === room ? state.roomChat : { ...state.roomChat, [server]: room },
  }
}

export function discardWorkspace(state: Workspace, server: string) {
  requested.delete(server)
  const views = { ...state.views }
  const selected = { ...state.selected }
  const roomChat = { ...state.roomChat }
  delete views[server]
  delete selected[server]
  delete roomChat[server]
  return { views, selected, roomChat }
}

function current(state: Workspace, server: string, view: ServerView) {
  const previous = state.views[server]
  return !previous || previous.ownUserId === view.ownUserId ? state.selected[server] : undefined
}

export function selectDestination(state: Workspace, server: string, view: ServerView) {
  const pending = requested.get(server)
  const ready = pending?.user === view.ownUserId && hasDestination(view, pending.id)
  if (ready || pending?.user !== view.ownUserId) requested.delete(server)
  const previous = current(state, server, view)
  const channel = workspaceDestination(
    view,
    server,
    ready ? pending.id : previous,
    lastConversation(server, view.ownUserId),
  )
  return selection(
    state,
    server,
    view,
    channel,
    previous === channel && state.roomChat[server] === channel,
  )
}

export async function restoreWorkspace(
  server: string,
  store: StoreApi<Workspace>,
  read: (server: string) => Promise<ServerView>,
  valid: () => boolean,
) {
  // Welcome lists only recent DMs. Verify membership before opening history.
  let view = await read(server)
  while (valid() && revisions.fresh(server, view.stamp)) {
    const saved = lastConversation(server, view.ownUserId)
    if (
      saved?.kind !== 'dm' ||
      !view.moreDirectMessages ||
      view.directMessages.some((dm) => dm.id === saved.id) ||
      hasDestination(view, current(store.getState(), server, view))
    )
      break
    if (store.getState().views[server]) store.setState((s) => discardWorkspace(s, server))
    const more = await loadDmPage(server)
    if (!valid()) return
    view = await read(server)
    if (!more) break
  }
  return view
}
