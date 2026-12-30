// Keeps the apps of each server in step (#87, #243): which there are, their
// files, and what they keep. It starts when someone opens the server, and goes
// on until they leave it. While offline, everything stays as it was last.
import { useEffect } from 'react'
import { create } from 'zustand'
import type { AppsEvent } from '../../lib/generated/AppsEvent'
import type { AppUpdateView } from '../../lib/generated/AppUpdateView'
import type { ServerApp } from '../../lib/generated/ServerApp'
import { useAppStore } from '../../store/app-store'
import { appFile, changeApp, onAppsEvent, unwatchApp, watchApp, watchApps } from './api'
import { readApp, type AppFile } from './file'
import { setApps, type InstalledApp, type Save } from './installed'
import { learn, nothingKnown, viewData, wantedChanges, type Known } from './shared'

/** The apps this member may know about, also those someone manages but can't use. */
export interface ServerApps {
  apps: ServerApp[]
  /** Read since the last time the connection dropped. */
  current: boolean
}
const useLists = create<Record<string, ServerApps>>(() => ({}))
const NONE: ServerApps = { apps: [], current: false }
export const useServerApps = (server: string) => useLists((s) => s[server] ?? NONE)

/** By hash, so an app that is on two servers is read once. */
const useFiles = create<Record<string, AppFile>>(() => ({}))
/** The file of an app here, when it has been read. */
export function useAppFile(app: ServerApp | undefined) {
  return useFiles((s) => (app ? s[app.hash] : undefined))
}

const FIRST_RETRY_MS = 2000
const LAST_RETRY_MS = 60_000
/** Files that are read at once. */
const AT_ONCE = 2

const codeOf = (error: unknown) =>
  error && typeof error === 'object' && 'code' in error ? error.code : ''

/** One version of one app. An update runs beside the old one until it's ready. */
interface Copy {
  hash: string
  watch: number
  /** The connection it was last asked for on. */
  asked: number
  known: Known
  /** What came last was complete. */
  whole: Known | null
}

/** An earlier round that someone looks at. */
interface Look extends Copy {
  day: string
}

/** A round that cards in chat show. */
interface Held {
  app: string
  day: string
  /** How many show it. */
  cards: number
  /** While it's open, it comes with the app. */
  look: Look | null
}

let watches = 0

class Live {
  private readonly shown = new Map<string, Copy>()
  private readonly next = new Map<string, Copy>()
  private readonly looks = new Map<string, Look>()
  private readonly held = new Map<string, Held>()
  private readonly holders = new Map<string, NonNullable<InstalledApp['hold']>>()
  /** The connection each file that isn't here yet was asked for on. */
  private readonly reading = new Map<string, number>()
  private built = new Map<
    string,
    {
      app: ServerApp
      whole: Known
      look?: Known
      rounds: [string, Known][]
      file: AppFile
      made: InstalledApp
    }
  >()
  private list: ServerApp[] = []
  private connection = 0
  private ended = false

  constructor(
    readonly server: string,
    readonly user: string,
  ) {
    this.again()
  }

  /** Asks for everything: the connection is new, or something was missed. */
  again() {
    const connection = ++this.connection
    this.stale()
    this.keepAsking(
      () => watchApps(this.server),
      () => connection === this.connection,
    )
  }

  /** Until the next list, nobody can tell what has changed. */
  stale() {
    useLists.setState((all) => {
      const old = all[this.server]
      return old?.current ? { ...all, [this.server]: { ...old, current: false } } : all
    })
  }

  end() {
    this.ended = true
    for (const copy of this.copies()) void unwatchApp(this.server, copy.watch).catch(() => {})
    setApps(this.server, [])
    useLists.setState(
      (all) => Object.fromEntries(Object.entries(all).filter(([id]) => id !== this.server)),
      true,
    )
    forget()
  }

  hear(event: AppsEvent) {
    if (event.kind === 'again') this.again()
    else if (event.kind === 'list') this.hearList(event.apps)
    else if (event.kind === 'update') this.hearUpdate(event.update)
    else this.hearEnd(event.watchId)
  }

  /** The files it needs, also of an old version that still runs. */
  hashes() {
    return [...this.list, ...this.copies()].map(({ hash }) => hash)
  }

  private *copies() {
    yield* this.shown.values()
    yield* this.next.values()
    yield* this.looks.values()
    for (const { look } of this.held.values()) if (look) yield look
  }

  private hearList(apps: ServerApp[]) {
    this.list = apps
    useLists.setState((all) => ({ ...all, [this.server]: { apps, current: true } }))
    const usable = new Map(apps.filter((app) => app.canUse).map((app) => [app.id, app]))
    for (const kept of [this.shown, this.next])
      for (const [id, copy] of kept) {
        const wanted = usable.get(id)
        if (!wanted || (kept === this.next && wanted.hash !== copy.hash)) this.drop(kept, id)
      }
    for (const [id, look] of this.looks) {
      const hash = usable.get(id)?.hash
      if (hash === undefined) this.drop(this.looks, id)
      else {
        look.hash = hash
        this.watch(id, look)
      }
    }
    for (const held of this.held.values()) {
      const hash = usable.get(held.app)?.hash
      if (hash === undefined) this.release(held)
      else if (held.look) {
        held.look.hash = hash
        this.watch(held.app, held.look)
      }
    }
    for (const app of apps) this.read(app)
    for (const [id, { hash }] of usable) {
      let copy = this.shown.get(id)
      if (copy?.hash !== hash) {
        copy = this.next.get(id)
        if (!copy) {
          copy = { hash, watch: ++watches, asked: 0, known: nothingKnown(), whole: null }
          this.next.set(id, copy)
        }
      }
      this.watch(id, copy)
      // After an update, the old version goes on until the new one is ready.
      const old = this.shown.get(id)
      if (old && old !== copy) this.watch(id, old)
    }
    this.show()
    forget()
  }

  private hearUpdate(update: AppUpdateView) {
    for (const copy of this.copies()) {
      if (copy.watch !== update.watchId) continue
      copy.known = learn(copy.known, update)
      if (update.more) return
      copy.whole = copy.known
      return this.show()
    }
  }

  private hearEnd(watch: number) {
    for (const kept of [this.shown, this.next, this.looks])
      for (const [id, copy] of kept) if (copy.watch === watch) kept.delete(id)
    for (const held of this.held.values()) if (held.look?.watch === watch) held.look = null
    this.show()
  }

  private drop(kept: Map<string, Copy> | Map<string, Look>, id: string) {
    const copy = kept.get(id)
    kept.delete(id)
    // The server may have ended it already.
    if (copy) void unwatchApp(this.server, copy.watch).catch(() => {})
  }

  private release(held: Held) {
    if (held.look) void unwatchApp(this.server, held.look.watch).catch(() => {})
    held.look = null
  }

  /** A card shows the round of `day`, until the answer is called. */
  private hold(app: string, day: string) {
    const key = JSON.stringify([app, day])
    const held = this.held.get(key) ?? { app, day, cards: 0, look: null }
    this.held.set(key, held)
    held.cards++
    this.show()
    return () => {
      if (--held.cards) return
      this.held.delete(key)
      this.release(held)
      this.show()
    }
  }

  /** The same function each time, so that a card asks once. */
  private holds(app: string) {
    let hold = this.holders.get(app)
    if (!hold) this.holders.set(app, (hold = (day) => this.hold(app, day)))
    return hold
  }

  /** The rounds of cards that are here. The open one is in `open` already. */
  private roundsOf(app: string, open: Copy, before?: Known): [string, Known][] {
    const rounds: [string, Known][] = []
    for (const held of this.held.values()) {
      const { day } = held
      if (held.app !== app) continue
      if (open.whole!.round?.day === day) {
        this.release(held)
        continue
      }
      if (!held.look) {
        // When it closes, it stays as it was until the server has said how it is.
        const whole = before?.round?.day === day ? before : null
        held.look = newLook(open.hash, day, whole)
        this.watch(app, held.look)
      }
      if (held.look.whole) rounds.push([day, held.look.whole])
    }
    return rounds
  }

  /** Shows an earlier round, or the open one again. */
  private look(id: string, day: string | null) {
    const open = this.shown.get(id)
    if (!open || this.looks.get(id)?.day === day) return
    this.drop(this.looks, id)
    // Days are written so that they sort by date.
    if (day !== null && open.known.round && day < open.known.round.day) {
      const look = newLook(open.hash, day)
      this.looks.set(id, look)
      this.watch(id, look)
    }
    this.show()
  }

  private watch(id: string, copy: Copy | Look) {
    const { connection } = this
    if (copy.asked === connection) return
    copy.asked = connection
    this.keepAsking(
      () => watchApp(this.server, id, copy.watch, 'day' in copy ? copy.day : null),
      () => copy.asked === this.connection && [...this.copies()].includes(copy),
    )
  }

  private read({ id, hash }: ServerApp) {
    const { connection } = this
    if (useFiles.getState()[hash] || this.reading.get(hash) === connection) return
    this.reading.set(hash, connection)
    const done = () => {
      if (this.reading.get(hash) === connection) this.reading.delete(hash)
    }
    const wanted = () => {
      if (connection === this.connection && this.list.some((app) => app.hash === hash)) return true
      // The app may come back, and then someone has to ask again.
      done()
      return false
    }
    this.keepAsking(
      () =>
        inTurn(async () => {
          if (!wanted()) return
          const text = await appFile(this.server, id, hash)
          done()
          try {
            useFiles.setState({ [hash]: readApp(text) })
          } catch (error) {
            // Asking again brings the same file.
            console.warn('Sideband can’t read an app:', error)
          }
          this.show()
        }),
      wanted,
    )
  }

  /** Until it works or isn't wanted. Without a connection, the next one asks again. */
  private keepAsking(ask: () => Promise<unknown>, wanted: () => boolean) {
    let wait = FIRST_RETRY_MS
    const go = () => {
      if (this.ended || !wanted()) return
      ask().catch((error: unknown) => {
        console.warn('Sideband couldn’t ask about an app:', codeOf(error) || error)
        setTimeout(go, wait)
        wait = Math.min(LAST_RETRY_MS, wait * 2)
      })
    }
    go()
  }

  /** Gives the rest of Sideband the apps that are ready. */
  private show() {
    if (this.ended) return
    const files = useFiles.getState()
    const built: typeof this.built = new Map()
    for (const app of this.list) {
      const next = this.next.get(app.id)
      if (next?.whole && files[next.hash]) {
        this.drop(this.shown, app.id)
        this.shown.set(app.id, next)
        this.next.delete(app.id)
      }
      const copy = this.shown.get(app.id)
      const file = copy && files[copy.hash]
      if (!copy?.whole || !file) continue
      const { whole } = copy
      const old = this.built.get(app.id)
      // Until the round someone chose is here, the one before it stays.
      const chosen = this.looks.get(app.id)
      const look = chosen && (chosen.whole ?? old?.look)
      const rounds = this.roundsOf(app.id, copy, old?.whole)
      const same =
        old?.app === app &&
        old.whole === whole &&
        old.file === file &&
        old.look === look &&
        old.rounds.length === rounds.length &&
        old.rounds.every(([day, known], at) => rounds[at]![0] === day && rounds[at]![1] === known)
      const made = same ? old.made : this.make(app, file, whole, look, rounds)
      built.set(app.id, same ? old : { app, whole, look, rounds, file, made })
    }
    const before = [...this.built.values()]
    const now = [...built.values()]
    this.built = built
    if (now.length !== before.length || now.some((one, at) => one !== before[at]))
      setApps(
        this.server,
        now.map(({ made }) => made),
      )
  }

  private make(
    app: ServerApp,
    file: AppFile,
    known: Known,
    look: Known | undefined,
    rounds: [string, Known][],
  ): InstalledApp {
    const save =
      ({ round }: Known): Save =>
      async (changes, id) => {
        const wanted = wantedChanges(changes, id)
        if (wanted.length) await changeApp(this.server, app.id, round?.day ?? null, wanted)
      }
    const round = (known: Known) => ({
      data: viewData(file.rules, known, this.user),
      save: save(known),
      ...(known.chat && { chat: known.chat }),
    })
    return {
      id: app.id,
      name: file.name,
      icon: file.icon,
      places: file.places,
      code: file.code,
      ...round(known),
      addedBy: app.installedBy,
      rules: file.rules,
      ...(look && { earlier: round(look) }),
      ...(known.round && {
        rounds: Object.fromEntries(rounds.map(([day, known]) => [day, round(known)])),
        hold: this.holds(app.id),
        goTo: (day) => this.look(app.id, day),
      }),
    }
  }
}

const newLook = (hash: string, day: string, whole: Known | null = null): Look => ({
  hash,
  day,
  watch: ++watches,
  asked: 0,
  known: whole ?? nothingKnown(),
  whole,
})

const lanes = Array.from({ length: AT_ONCE }, () => Promise.resolve() as Promise<unknown>)
let lane = 0
/** One after another, so that many large files don't come at once. */
function inTurn<T>(work: () => Promise<T>): Promise<T> {
  const at = lane++ % AT_ONCE
  const result = lanes[at]!.then(work)
  lanes[at] = result.catch(() => {})
  return result
}

const lives = new Map<string, Live>()
let listening = false

/** Lets go of files that no server needs any more. */
function forget() {
  const kept = new Set([...lives.values()].flatMap((live) => live.hashes()))
  const files = useFiles.getState()
  if (Object.keys(files).some((hash) => !kept.has(hash)))
    useFiles.setState(
      Object.fromEntries(Object.entries(files).filter(([hash]) => kept.has(hash))),
      true,
    )
}

const LEFT = ['disconnected', 'failed']

function listen() {
  if (listening) return
  listening = true
  void onAppsEvent(({ serverId, event }) => lives.get(serverId)?.hear(event)).then(() => {
    // Something may have come before anyone listened.
    lives.forEach((live) => live.again())
  })
  useAppStore.subscribe(({ servers }) => {
    for (const [id, live] of lives) {
      const kind = servers.find((server) => server.id === id)?.status.kind
      if (kind && !LEFT.includes(kind)) {
        if (kind !== 'connected') live.stale()
        continue
      }
      lives.delete(id)
      live.end()
    }
  })
}

/** Follows the apps of the server that shows, and goes on when another does. */
export function useLiveApps(server: string, user: string | undefined) {
  useEffect(() => {
    if (!user) return
    listen()
    const live = lives.get(server)
    if (live?.user === user) return
    live?.end()
    lives.set(server, new Live(server, user))
  }, [server, user])
}
