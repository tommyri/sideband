import type { StoreApi } from 'zustand'
import type { ServerView } from '../../lib/generated/ServerView'

// Not a channel ID. Selecting the inbox cannot mount chat or mark messages read.
export const inboxPage = 'direct-messages'

// An app's own room isn't a channel either. The workspace shows Welcome when
// the app is gone.
const APP = 'app:'
export const appPage = (app: string) => APP + app
export const pageApp = (id: string | undefined) =>
  id?.startsWith(APP) ? id.slice(APP.length) : undefined

// An empty selection is Welcome. Only a member action opens a conversation.
// A voice seat is independent of this selection, even during call recovery.
export interface Workspace {
  views: Record<string, ServerView>
  selected: Record<string, string>
  // A message link can bring even the active room's conversation into the
  // main pane alongside search results. Returning to voice clears this mode.
  messageDestination?: { server: string; channel: string }
  select: (server: string, channel: string, options?: { message: boolean }) => void
}

// Creation and message links can precede the channel or DM membership event.
const requested = new Map<string, { id: string; user: string }>()

export function visible(view: ServerView, id: string) {
  return (
    id === inboxPage ||
    pageApp(id) !== undefined ||
    view.channels.some((c) => c.id === id && (c.kind === 2 || c.roomChat)) ||
    view.directMessages.some((dm) => dm.id === id)
  )
}

export function workspace(set: StoreApi<Workspace>['setState']): Workspace {
  return {
    views: {},
    selected: {},
    select: (server, channel, options) =>
      set((s) => {
        const view = s.views[server]
        if (view && channel && !visible(view, channel))
          requested.set(server, { id: channel, user: view.ownUserId })
        else requested.delete(server)
        return {
          selected: { ...s.selected, [server]: channel },
          messageDestination: options?.message ? { server, channel } : undefined,
        }
      }),
  }
}

export function discardWorkspace(state: Workspace, server: string) {
  requested.delete(server)
  const views = { ...state.views }
  const selected = { ...state.selected }
  delete views[server]
  delete selected[server]
  return {
    views,
    selected,
    messageDestination:
      state.messageDestination?.server === server ? undefined : state.messageDestination,
  }
}

export function selectDestination(state: Workspace, server: string, view: ServerView) {
  const pending = requested.get(server)
  const previous = state.views[server]
  const sameUser = !previous || previous.ownUserId === view.ownUserId
  const id = pending?.user === view.ownUserId ? pending.id : state.selected[server]
  const channel = sameUser && id && visible(view, id) ? id : ''
  if (channel || pending?.user !== view.ownUserId) requested.delete(server)
  if (!channel && state.messageDestination?.server === server && (!sameUser || !pending))
    return { selected: { ...state.selected, [server]: channel }, messageDestination: undefined }
  return channel === state.selected[server]
    ? {}
    : { selected: { ...state.selected, [server]: channel } }
}
