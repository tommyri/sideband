// Runs before Sideband's own code, which looks for native code when it loads.
// It keeps apps as the server does, as far as the desktop can tell.
import type { AppsEvent } from '../src/lib/generated/AppsEvent'
import type { AppEntryView } from '../src/lib/generated/AppEntryView'
import type { ServerApp } from '../src/lib/generated/ServerApp'
import { madeUpNative } from './app-fixture'
import ocean from './apps/ocean.js?raw'
import { connectRoom } from './connected-room.mjs'
import { liveSettings } from './live-settings.mjs'

const asked = new URLSearchParams(location.search)
const NAMES = ['Mina', 'Owen', 'Alex']

connectRoom({
  roomName: 'Green Room',
  startInVoice: false,
  members: NAMES.map((name) => ({
    id: name.toLowerCase(),
    username: name.toLowerCase(),
    displayName: name,
    roleName: 'Members',
    roleColor: null,
    rolePosition: 0,
    presence: 'online',
    activity: '',
  })),
  permissions: {
    canManageServer: true,
    canManageRoles: true,
    canManageChannels: true,
    canModerateMembers: true,
    canManageWebhooks: true,
    canManageEmoji: true,
    canViewAuditLog: true,
    canManageApps: true,
  },
})

liveSettings()

/** A picture that an author could have put in the file. */
function picture(width: number, height: number, draw: (at: CanvasRenderingContext2D) => void) {
  const canvas = Object.assign(document.createElement('canvas'), { width, height })
  draw(canvas.getContext('2d')!)
  return canvas.toDataURL('image/png').split(',')[1]!
}
const icon = picture(96, 96, (at) => {
  at.fillStyle = '#1b4f6b'
  at.fillRect(0, 0, 96, 96)
  at.fillStyle = '#ff9d86'
  at.beginPath()
  at.moveTo(18, 40)
  at.quadraticCurveTo(56, 8, 74, 44)
  at.lineTo(76, 78)
  at.lineTo(60, 60)
  at.quadraticCurveTo(48, 44, 18, 40)
  at.fill()
})
const sea = picture(672, 680, (at) => {
  const water = [
    '#b9d9d6',
    '#fbe3bd',
    '#3f9ea6',
    '#277f93',
    '#1b607d',
    '#174866',
    '#12324d',
    '#0d2238',
  ]
  water.forEach((color, i) => {
    at.fillStyle = color
    at.fillRect(0, i * 85, 672, 86)
  })
  ;[430, 260, 560, 320].forEach((deep, i) => {
    at.fillStyle = '#b79bff'
    at.fillRect(120 + i * 110, 110, 8, deep - 110)
    at.fillStyle = '#f2f5f6'
    at.beginPath()
    at.arc(124 + i * 110, deep, 24, 0, 7)
    at.fill()
  })
})

// ocean.js is older than the rules, and wants its dives another way.
const code = `const host = app
{
  const name = (id) => id.split('-').at(-1).replace(/^./, (first) => first.toUpperCase())
  const dives = ({ all }) =>
    all.map(({ by, rounds }) => ({
      id: by,
      name: name(by),
      rounds: rounds.map(({ points }) => ({ answer: 'An answer', points: Number(points) })),
    }))
  const app = ({ view }) =>
    host({
      view: (data) => {
        if (!data.dives.all.length)
          return data.where === 'line' ? { text: 'Nobody has dived yet' } : [{ text: 'Nobody has dived yet' }]
        return view({ ...data, dives: dives(data.dives) })
      },
      actions: {
        dive: ({ dives, me }) => {
          const { id, rounds } = dives.all.find(({ by }) => by === me)
          return [{ change: 'dives', id, to: { rounds: [...rounds, { points: '85' }] } }]
        },
      },
    })
${ocean}
}`
export function makeFile({ version = '1.0', extra = false, ...more } = {}) {
  return JSON.stringify({
    sideband: 1,
    app: JSON.stringify({
      id: 'krillion',
      version,
      author: 'Mina',
      rules: {
        format: 1,
        name: 'Krillion',
        round: { every: 'day', at: '10:00', in: 'Europe/Oslo' },
        data: {
          dives: {
            list: {
              rounds: {
                rows: 'Rounds',
                of: { points: { pick: 'Points', choices: ['10', '30', '85', '100'] } },
              },
            },
            see: 'added',
            shows: 'who',
            each: 1,
            change: 'owner',
          },
          ...(extra && { cheers: { list: { text: { text: 'Cheer', max: 80 } }, see: 'everyone' } }),
        },
      },
      places: ['line', 'room'],
      icon,
      picture: sea,
      code,
      ...more,
    }),
    key: 'mina',
    signature: 'fine',
  })
}

type Args = Record<string, unknown>
type Invoke = (command: string, args: Args, options?: unknown) => Promise<unknown>
const bridge = (
  window as unknown as {
    __TAURI_INTERNALS__: { invoke: Invoke; runCallback: (id: number, value: unknown) => void }
  }
).__TAURI_INTERNALS__
const { invoke } = bridge

const DAY = 86_400_000
interface Kept {
  app: ServerApp
  file: string
  entries: AppEntryView[]
}
const failure = (code: string, detail?: string) => ({ code, message: code, detail })
export const server = {
  makeFile,
  apps: [] as Kept[],
  calls: [] as [string, Args][],
  /** The next change fails with this. */
  fails: null as null | { code: string; message?: string },
  /** The next change is made, but its answer gets lost. */
  loses: false,
  /** Apps that have been started. */
  ran: 0,
  roles: [
    { id: 'admin', name: 'Admin' },
    { id: 'mod', name: 'Mod' },
    { id: 'game', name: 'Game night' },
  ],
  add(file = makeFile(), by = 'jules', roles: string[] | null = null) {
    const { rules, version, author, places } = JSON.parse(JSON.parse(file).app)
    const app: ServerApp = {
      id: `app${server.apps.length + 1}`,
      name: rules.name,
      version,
      author,
      hash: `${rules.name} ${version}`,
      places,
      canUse: true,
      installedBy: by,
      settings: {
        revision: 1,
        everyone: !roles,
        roleIds: roles ?? [],
        installedAt: Date.now(),
        removedAt: null,
        deletesAt: null,
      },
    }
    server.apps.push({ app, file, entries: [] })
    server.list()
    return app.id
  },
  change(id: string, to: Partial<ServerApp>, settings: Partial<ServerApp['settings']> = {}) {
    const kept = find(id)
    const now = kept.app.settings!
    kept.app = {
      ...kept.app,
      ...to,
      settings: { ...now, ...settings, revision: now.revision + 1 },
    }
    server.list()
  },
  list: () => emit({ kind: 'list', apps: server.apps.map(({ app }) => app) }),
}
const find = (id: unknown) => {
  const kept = server.apps.find(({ app }) => app.id === id)
  if (!kept) throw failure('not_found')
  return kept
}
const heard = new Set<number>()
const emit = (event: AppsEvent) =>
  heard.forEach((id) => bridge.runCallback(id, { payload: { serverId: 'night', event } }))

function check(text: string, id: unknown) {
  if (text.includes('"signature":"changed"')) throw failure('app_changed')
  let app
  try {
    app = JSON.parse(JSON.parse(text).app)
  } catch {
    throw failure('app_not_an_app')
  }
  const same = server.apps.find((kept) => kept.app.name === app.rules.name)
  if (same && !id)
    throw failure(
      same.app.settings!.removedAt === null ? 'app_installed' : 'app_removed',
      same.app.id,
    )
  if (id && same?.app.id !== id) throw failure('app_other_app')
  return { name: app.rules.name, version: app.version, author: app.author }
}

const native = madeUpNative({ asked: 0, refuses: false })
const commands: Record<string, (args: Args) => unknown> = {
  app_roles: () => server.roles,
  watch_apps: () => server.list(),
  watch_app: ({ appId, watchId }) =>
    emit({
      kind: 'update',
      update: {
        watchId: watchId as number,
        reset: true,
        more: false,
        round: {
          day: '2026-12-29',
          opens: Date.now() - 1000,
          closes: Date.now() + DAY,
          open: true,
        },
        manager: true,
        lists: [
          {
            name: 'dives',
            entries: find(appId).entries,
            removed: [],
            facts: { count: 0, who: [], waiting: [] },
          },
        ],
      },
    }),
  unwatch_app: () => {},
  app_file: ({ appId }) => find(appId).file,
  check_app_file: ({ appId, file }) => check(file as string, appId),
}
const changes: Record<string, (args: Args) => unknown> = {
  install_app: ({ file, roles }) => server.add(file as string, 'jules', roles as string[] | null),
  update_app({ appId, file }) {
    const { version } = JSON.parse(JSON.parse(file as string).app)
    find(appId).file = file as string
    server.change(appId as string, { version, hash: `Krillion ${version}` })
  },
  set_app_access({ appId, revision, roles }) {
    if (find(appId).app.settings!.revision !== revision) throw failure('conflict')
    server.change(
      appId as string,
      {},
      { everyone: !roles, roleIds: [...((roles as string[]) ?? [])].sort() },
    )
  },
  remove_app: ({ appId }) =>
    server.change(
      appId as string,
      { canUse: false },
      { removedAt: Date.now(), deletesAt: Date.now() + 7 * DAY },
    ),
  restore_app: ({ appId }) =>
    server.change(appId as string, { canUse: true }, { removedAt: null, deletesAt: null }),
  delete_app({ appId }) {
    server.apps = server.apps.filter(({ app }) => app.id !== appId)
    server.list()
  },
}
bridge.invoke = async (command, args, options) => {
  if (command === 'plugin:event|listen' && args.event === 'ss://apps') {
    heard.add(args.handler as number)
    return args.handler
  }
  if (command === 'plugin:event|unlisten') heard.delete(args.eventId as number)
  if (command === 'start_app') server.ran++
  if (native[command]) return native[command](args as Record<string, string>)
  if (changes[command]) {
    server.calls.push([command, args])
    await new Promise((done) => setTimeout(done, 60))
    const fails = server.fails
    server.fails = null
    if (fails) throw fails
    const answer = changes[command](args)
    if (server.loses) throw failure('timeout')
    return answer
  }
  if (commands[command]) return commands[command](args)
  return invoke(command, args, options)
}
if (asked.has('installed')) server.add()
