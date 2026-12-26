// Runs one app's code, away from everything else (#239). Data goes in, a view
// comes out, and what someone presses goes back by name. public/app-worker.js
// is the other side.
//
// Nothing here ends an app that never answers. Whoever starts one must stop it.
import { checkView, type AppPart, type Data } from './view'

export interface RunningApp {
  /** Settles when the app's code has run. */
  ready: Promise<void>
  /** Draws the app with this data. */
  view(data: Data): Promise<AppPart[]>
  /** Tells the app that someone pressed an action. It answers with the changes it wants. */
  act(name: string, data: Data, value?: Data): Promise<Data>
  /** Ends it at once for Sideband. The system can take seconds to end code that is stuck. */
  stop(): void
}

type Question =
  | { kind: 'start'; code: string }
  | { kind: 'view'; data: Data }
  | { kind: 'act'; name: string; data: Data; value: Data }
type Waiting = { resolve: (answer: Data) => void; reject: (error: Error) => void }

/** Same limit as the worker's, in case the app got around that one. */
const MAX_SIZE = 262_144

export function startApp(code: string): RunningApp {
  const worker = new Worker('/app-worker.js')
  const waiting = new Map<number, Waiting>()
  let count = 0
  let stopped: Error | undefined

  const end = (why: Error) => {
    if (stopped) return
    stopped = why
    worker.terminate()
    for (const { reject } of waiting.values()) reject(why)
    waiting.clear()
  }
  const ask = (question: Question) =>
    new Promise<Data>((resolve, reject) => {
      if (stopped) throw stopped
      const n = ++count
      worker.postMessage({ n, question })
      waiting.set(n, { resolve, reject })
    })

  worker.onmessage = ({ data }: MessageEvent<unknown>) => {
    const reply = (data ?? {}) as { n?: unknown; ok?: unknown; error?: unknown }
    const asked = typeof reply.n === 'number' ? waiting.get(reply.n) : undefined
    if (!asked) return
    waiting.delete(reply.n as number)
    if (typeof reply.ok !== 'string' || reply.ok.length > MAX_SIZE) {
      const why = typeof reply.error === 'string' ? reply.error.slice(0, 500) : 'The app failed.'
      return asked.reject(new Error(why))
    }
    try {
      asked.resolve(JSON.parse(reply.ok) as Data)
    } catch {
      asked.reject(new Error('The app failed.'))
    }
  }
  worker.onerror = (event) => {
    event.preventDefault()
    end(new Error('The app couldn’t run.'))
  }

  const ready = ask({ kind: 'start', code }).then(() => undefined)
  // An app that can't start is no use later either.
  ready.catch(end)
  return {
    ready,
    view: async (data) => checkView(await ask({ kind: 'view', data })),
    act: (name, data, value = null) => ask({ kind: 'act', name, data, value }),
    stop: () => end(new Error('The app was stopped.')),
  }
}
