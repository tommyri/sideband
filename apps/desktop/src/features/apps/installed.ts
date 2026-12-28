// The apps on each server, and where this member keeps one open (#244).
//
// Nothing fills this yet, so no app shows. Installing apps (#87) and shared
// data (#243) will, through setApps. Until then, only the test pages do.
import { create } from 'zustand'
import type { Data, Raw } from './check'

/** Where an app can show. Its author picks which. */
export type Place = 'line' | 'card' | 'beside' | 'room'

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
  save: (changes: Data) => Promise<void>
  /** The member who added it. */
  addedBy?: string
}

interface Apps {
  apps: Record<string, InstalledApp[]>
  /** The app a message shows as a card, by server and message. */
  posts: Record<string, Record<string, string>>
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

export const useApps = create<Apps>(() => ({ apps: {}, posts: {}, beside: readBeside() }))

export function setApps(server: string, apps: InstalledApp[], posts: Record<string, string> = {}) {
  useApps.setState((old) => ({
    apps: { ...old.apps, [server]: apps },
    posts: { ...old.posts, [server]: posts },
  }))
}

const NONE: InstalledApp[] = []
export const useInstalled = (server: string) => useApps((s) => s.apps[server] ?? NONE)

/** Finds the app that a message shows, if it is still installed. */
export function usePosted(server: string) {
  const posts = useApps((s) => s.posts[server])
  const apps = useInstalled(server)
  return (message: string) => {
    const id = posts?.[message]
    return id === undefined
      ? undefined
      : apps.find((app) => app.id === id && app.places.includes('card'))
  }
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
