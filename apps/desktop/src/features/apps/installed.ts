// The apps on each server, and where this member keeps one open (#244).
// live.ts fills it, through setApps.
import { create } from 'zustand'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
import { isRaw, type Data, type Raw } from './check'
import type { Rules } from './file'

/** Where an app can show. Its author picks which. */
export type Place = 'line' | 'card' | 'beside' | 'room'

/** `id` is for what is added first, so that sending it again adds nothing. */
export type Save = (changes: Data, id?: string) => Promise<void>

export interface InstalledApp {
  /** The app on this server. */
  id: string
  name: string
  /** The address of its picture. */
  icon?: string
  places: Place[]
  code: string
  /** What the app gets to draw from. Sideband adds where it shows. */
  data: Raw
  /** Settles when the server has the changes, and fails if it doesn't. */
  save: Save
  /** What the app says about its data. Its forms need it. */
  rules?: Rules
  /** The channel of the chat beside it, when this member may read it. */
  chat?: string
  /** The earlier round this member looks at, in every place but the channel list and chat. */
  earlier?: { data: Raw; save: Save; chat?: string }
  /** Earlier rounds that cards in chat show, by the day they started. */
  rounds?: Record<string, { data: Raw; save: Save; chat?: string }>
  /** Keeps the round of a card here until the answer is called. */
  hold?: (day: string) => () => void
  /** Shows the round that started on `day`, or the open one. */
  goTo?: (day: string | null) => void
  /** The member who added it. */
  addedBy?: string
}

interface Apps {
  apps: Record<string, InstalledApp[]>
  /** The app beside chat, by server and account. */
  beside: Record<string, string>
}

const KEY = 'sideband.apps.beside'
function readBeside(): Record<string, string> {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(KEY) ?? '{}')
    if (typeof saved === 'object' && saved && !Array.isArray(saved))
      return Object.fromEntries(Object.entries(saved).filter(([, app]) => typeof app === 'string'))
  } catch {
    // Damaged or not readable. Then nothing is open.
  }
  return {}
}

export const useApps = create<Apps>(() => ({ apps: {}, beside: readBeside() }))

export function setApps(server: string, apps: InstalledApp[]) {
  useApps.setState((old) => ({ apps: { ...old.apps, [server]: apps } }))
}

const NONE: InstalledApp[] = []
export const useInstalled = (server: string) => useApps((s) => s.apps[server] ?? NONE)

/** Finds the app that posted a message, if this member can use it. */
export function usePosted(server: string) {
  const apps = useInstalled(server)
  return ({ appPost }: Pick<BridgeMessage, 'appPost'>) =>
    appPost && apps.find((app) => app.id === appPost.app && app.places.includes('card'))
}

/** What a card in chat shows: the open round, or the earlier one it is about. */
export function roundIn(app: InstalledApp, day: string) {
  const open = app.data.round
  // An app without rounds shows how things are now.
  return !open || (isRaw(open) && open.day === day) ? app : app.rounds?.[day]
}

const besideKey = (server: string, user: string) => JSON.stringify([server, user])

/** The app beside chat stays there between channels and after a restart. */
export const useBeside = (server: string, user: string | undefined) =>
  useApps((s) => {
    const id = user && s.beside[besideKey(server, user)]
    return id
      ? s.apps[server]?.find((app) => app.id === id && app.places.includes('beside'))
      : undefined
  })

export function putBeside(server: string, user: string, app: string | null) {
  const beside = { ...useApps.getState().beside }
  if (app === null) delete beside[besideKey(server, user)]
  else beside[besideKey(server, user)] = app
  useApps.setState({ beside })
  try {
    localStorage.setItem(KEY, JSON.stringify(beside))
  } catch {
    // Then it stays until Sideband closes.
  }
}
