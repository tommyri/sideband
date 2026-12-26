// Runs apps, away from everything else and within limits (#239). Data goes in,
// a view comes out, and what someone presses goes back by name.
//
// Few apps work at once, so that voice keeps a core. One that takes too long
// or too much memory is stopped, and it counts as working until the system has
// really ended it. An app keeps nothing between questions that it can rely on:
// Sideband may start it afresh at any time.
import type { AppWatch } from '../../lib/bindings'
import { invokeBridge } from '../../lib/tauri'
import { checkView, type AppPart, type Data } from './view'
import { openWorker, type AppWorker, type Question } from './worker'

export interface RunningApp {
  /** Settles when the app's code has run. */
  ready: Promise<void>
  /** Draws the app with this data. */
  view(data: Data): Promise<AppPart[]>
  /** Tells the app that someone pressed an action. It answers with the changes it wants. */
  act(name: string, data: Data, value?: Data): Promise<Data>
  stop(): void
}

/** Why everything fails that is asked of an app after Sideband stopped it. */
export class AppStopped extends Error {
  constructor(readonly why: 'time' | 'memory') {
    super(why === 'time' ? 'The app took too long.' : 'The app used too much memory.')
  }
}

/** How often Sideband looks at apps that are working, in milliseconds. Native
 * code keeps the time, because macOS holds back a covered page's timers. The
 * fastest app took 12 MB in every millisecond, so this is often. */
const LOOK = 50
/** Looks that an app may take for one answer: a second. The first can come early. */
const MOST_LOOKS = 20
/** Bytes that all apps together may add. */
const MOST_MEMORY = 512 * 1024 * 1024
/** Apps that stay ready. More than that, and the one unused longest is ended. */
const MOST_READY = 20

interface App {
  code: string
  worker?: AppWorker
  /** What it is doing now. */
  job?: Job
  looks: number
  /** Its last worker hasn't ended yet. */
  ending: boolean
  stopped?: Error
}
interface Job {
  app: App
  /** Without one, the app only starts. */
  question?: Question
  resolve: (answer: Data) => void
  reject: (error: Error) => void
}

const jobs: Job[] = []
/** Every app with a worker. The one unused longest comes first. */
const ready = new Set<App>()
let ending = 0
let mostWorking: Promise<number> | undefined
/** The least memory seen since the apps were last started afresh. */
let least: number[] | undefined
let tooMuch = false
let watching = false

const look = (wait: number) => invokeBridge<AppWatch>('watch_apps', { wait })
const working = () => [...ready].filter(({ job }) => job)

export function startApp(code: string): RunningApp {
  const app: App = { code, looks: 0, ending: false }
  const ask = (question?: Question) =>
    new Promise<Data>((resolve, reject) => {
      if (app.stopped) throw app.stopped
      jobs.push({ app, question, resolve, reject })
      void next()
    })
  const started = ask().then(() => undefined)
  // Everything asked later fails for the same reason.
  started.catch((error: Error) => stop(app, error))
  return {
    ready: started,
    view: async (data) => checkView(await ask({ kind: 'view', data })),
    act: (name, data, value = null) => ask({ kind: 'act', name, data, value }),
    stop: () => stop(app, new Error('The app was stopped.')),
  }
}

/** Starts as much of the waiting work as may run now. */
async function next() {
  mostWorking ??= look(0).then(({ working, memory }) => {
    least = memory
    return working
  })
  let most: number
  try {
    most = await mostWorking
  } catch {
    mostWorking = undefined
    for (const { reject } of jobs.splice(0)) reject(unmeasured())
    return
  }
  while (working().length + ending < most) {
    const job = jobs.find(({ app }) => !app.job && !app.ending)
    if (!job) return
    jobs.splice(jobs.indexOf(job), 1)
    void work(job)
  }
}

async function work(job: Job) {
  const { app, question, resolve, reject } = job
  app.job = job
  app.looks = 0
  if (!ready.has(app) && ready.size >= MOST_READY) {
    const unused = [...ready].find(({ job }) => !job)
    if (unused) end(unused)
  }
  ready.delete(app)
  ready.add(app)
  void watch()
  try {
    let { worker } = app
    if (!worker) {
      worker = app.worker = openWorker()
      const starting = worker.ask({ kind: 'start', code: app.code })
      // An app that can't start is no use later either.
      await starting.catch((error: Error) => {
        stop(app, error)
        throw error
      })
    }
    resolve(question ? await worker.ask(question) : null)
  } catch (error) {
    reject(error as Error)
  }
  app.job = undefined
  void next()
}

/** Ends the app's worker. The app can start again once that is gone. */
function end(app: App, why = new Error('The app was stopped.')) {
  const { worker } = app
  ready.delete(app)
  app.worker = undefined
  if (!worker) return
  app.ending = true
  ending++
  void worker.end(why).then(() => {
    app.ending = false
    ending--
    settle()
    void next()
  })
}

/** Ends the app for good. */
function stop(app: App, why: Error) {
  if (app.stopped) return
  app.stopped = why
  end(app, why)
  for (const job of jobs.filter((job) => job.app === app)) {
    jobs.splice(jobs.indexOf(job), 1)
    job.reject(why)
  }
}

/** Keeps an eye on the apps for as long as one is working. */
async function watch() {
  if (watching) return
  watching = true
  try {
    do limit((await look(LOOK)).memory)
    while (working().length)
  } catch {
    for (const app of working()) stop(app, unmeasured())
  }
  watching = false
}

function limit(memory: number[]) {
  for (const app of working()) if (++app.looks > MOST_LOOKS) stop(app, new AppStopped('time'))
  const added = memory.map((bytes, i) => bytes - (least?.[i] ?? bytes))
  least = memory.map((bytes, i) => bytes - Math.max(added[i] ?? 0, 0))
  if (!added.some((bytes) => bytes > MOST_MEMORY)) return
  // Nobody can say whose memory it is. An app that has been busy all along took
  // it. The others are quick, and only start afresh in case they kept it.
  for (const app of working()) if (app.looks > 1) stop(app, new AppStopped('memory'))
  if (tooMuch) return
  tooMuch = true
  for (const app of [...ready]) if (!app.job) end(app)
  settle()
}

/** Starts counting from here, once everything that took too much is gone. */
function settle() {
  if (!tooMuch || ending) return
  tooMuch = false
  least = undefined
}

const unmeasured = () => new Error('Apps can’t run here: Sideband couldn’t measure them.')
