/* PROOF OF CONCEPT, never merged. */
/* eslint-disable @typescript-eslint/no-explicit-any */
import { listen } from '@tauri-apps/api/event'
import { create } from 'zustand'
import { invokeBridge } from '../../lib/tauri'
import { useVoiceStore } from '../voice/store'

export interface Person {
  id: string
  name: string
}
export interface Manifest {
  name: string
  about: string
  icon: string
  author: string
  version: number
  posts: boolean
  views: string[]
  commands: Record<string, { about: string; takes: string }>
  round: { every: string } | null
  data: Record<string, any>
}
export interface Look {
  data: Record<string, any>
  me: Person
  members: Person[]
  now: number
  round: { number: number; name: string; today: number; closed: boolean }
  rounds: { number: number; name: string }[]
}
export interface Installed {
  id: string
  hash: string
  manifest: Manifest
  key: string
  asks: string[]
  channel: string | null
  hasPrevious: boolean
  manages: boolean
  look: Look
}
export interface Info {
  hash: string
  id: string
  manifest: Manifest
  asks: string[]
  key: string
  size: number
  source: string[]
}
export interface Project {
  room: string
  name: string
  folder: string
  info?: Info
  map?: string
  error?: string
  problems?: string[]
}
export interface RoomState {
  hash: string
  manifest: Manifest
  members: (Person & { manager: boolean })[]
  looks: Record<string, Look>
  proof: Record<string, { bytes: number; sealed: number; leaked: number; changed: boolean }>
  said: { text: string; card: number | null; at: number }[]
  now: number
  note: string | null
}

export const said = (e: unknown) =>
  e && typeof e === 'object' && 'message' in e ? String(e.message) : String(e)
export const isAppPage = (id?: string) => !!id && /^(app|dev|try|make):/.test(id)
export const openPage = (server: string, page: string) =>
  useVoiceStore.getState().select(server, page)

// ---------- Installed apps
interface Store {
  installed: Record<string, Installed[]>
  /** Goes up when an app on a server changes, so open cards look again. */
  turns: Record<string, number>
  projects: Project[]
  /** App files that are ready to run, by hash. */
  files: Record<string, Info>
}
export const useApps = create<Store>(() => ({
  installed: {},
  turns: {},
  projects: [],
  files: {},
}))

export const request = <T>(
  server: string,
  method: string,
  path: string[],
  query: Record<string, string> = {},
  body?: unknown,
) => invokeBridge<T>('apps_request', { server, method, path, query, body: body ?? null })

const loading = new Map<string, { now: Promise<void>; again?: Promise<void> }>()
/** Done once what it shows is at least as new as this moment. */
export function refreshApps(server: string): Promise<void> {
  // One request at a time, and one more if something changed meanwhile.
  const busy = loading.get(server)
  if (busy) return (busy.again ??= busy.now.then(() => refreshApps(server)))
  const now = (async () => {
    try {
      const apps = await request<Installed[]>(server, 'GET', [])
      useApps.setState((s) => ({ installed: { ...s.installed, [server]: apps } }))
      for (const app of apps) void load(server, app)
    } catch {
      /* It is asked again when the connection returns. */
    } finally {
      loading.delete(server)
    }
  })()
  loading.set(server, { now })
  return now
}
const fetching = new Set<string>()
async function load(server: string, app: Installed) {
  if (useApps.getState().files[app.hash] || fetching.has(app.hash)) return
  fetching.add(app.hash)
  try {
    keepFile(await openFile({ from: 'installed', server, app: app.id }))
  } catch {
    /* The next change tries again. */
  } finally {
    fetching.delete(app.hash)
  }
}
export const openFile = (source: object) => invokeBridge<Info>('apps_file', { source })
export function keepFile(info: Info) {
  useApps.setState((s) => ({ files: { ...s.files, [info.hash]: info } }))
  return info
}
export function appChanged(server: string, app: string) {
  const key = `${server}/${app}`
  useApps.setState((s) => ({ turns: { ...s.turns, [key]: (s.turns[key] ?? 0) + 1 } }))
  void refreshApps(server)
}
export const lookAt = (server: string, app: string, round: number) =>
  request<Look>(server, 'GET', [app], { round: String(round) })
export async function change(
  server: string,
  app: string,
  changes: any[],
  round?: number,
  channel?: string,
) {
  const look = await request<Look>(server, 'POST', [app, 'change'], {}, {
    changes,
    ...(round !== undefined && { round }),
    ...(channel && { channel }),
  })
  if (round === undefined)
    useApps.setState((s) => ({
      installed: {
        ...s.installed,
        [server]: (s.installed[server] ?? []).map((a) => (a.id === app ? { ...a, look } : a)),
      },
    }))
  return look
}

// ---------- Values that stay on this computer
const personalKey = (scope: string) => `sideband.app.${scope}`
export function readPersonal(scope: string): Record<string, any> {
  try {
    return JSON.parse(localStorage.getItem(personalKey(scope)) ?? '{}')
  } catch {
    return {}
  }
}
export function keepPersonal(scope: string, more: Record<string, any>) {
  if (Object.keys(more).length)
    localStorage.setItem(personalKey(scope), JSON.stringify({ ...readPersonal(scope), ...more }))
}

// ---------- Apps being made, and test rooms
const readProjects = () =>
  invokeBridge<Project[]>('apps_projects').then((projects) => useApps.setState({ projects }))
let listening = false
export function listenForProjects() {
  if (listening) return
  listening = true
  void readProjects()
  void listen('ss://apps-projects', () => void readProjects())
}
export const testRoom = (room: string, act: object, round?: number) =>
  invokeBridge<RoomState>('apps_room', { room, act, round: round ?? null })
