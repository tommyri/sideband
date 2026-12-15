import type { StoreApi } from 'zustand'
import type { ServerView } from '../../lib/generated/ServerView'

// An empty selection is Welcome. Only a member action opens a conversation.
// A voice seat is independent of this selection, even during call recovery.
export interface Workspace {
  views: Record<string, ServerView>
  selected: Record<string, string>
  select: (server: string, channel: string) => void
}

// Creation and message links can precede the channel or DM membership event.
const requested = new Map<string, { id: string; user: string }>()

function visible(view: ServerView, id: string) {
  return (
    view.channels.some((c) => c.id === id && (c.kind === 2 || c.roomChat)) ||
    view.directMessages.some((dm) => dm.id === id)
  )
}

export function workspace(set: StoreApi<Workspace>['setState']): Workspace {
  return {
    views: {},
    selected: {},
    select: (server, channel) =>
      set((s) => {
        const view = s.views[server]
        if (view && channel && !visible(view, channel))
          requested.set(server, { id: channel, user: view.ownUserId })
        else requested.delete(server)
        return { selected: { ...s.selected, [server]: channel } }
      }),
  }
}

export function discardWorkspace(state: Workspace, server: string) {
  requested.delete(server)
  const views = { ...state.views }
  const selected = { ...state.selected }
  delete views[server]
  delete selected[server]
  return { views, selected }
}

export function selectDestination(state: Workspace, server: string, view: ServerView) {
  const pending = requested.get(server)
  const previous = state.views[server]
  const sameUser = !previous || previous.ownUserId === view.ownUserId
  const id = pending?.user === view.ownUserId ? pending.id : state.selected[server]
  const channel = sameUser && id && visible(view, id) ? id : ''
  if (channel || pending?.user !== view.ownUserId) requested.delete(server)
  return channel === state.selected[server]
    ? {}
    : { selected: { ...state.selected, [server]: channel } }
}
