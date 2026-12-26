// The page's side of public/app-worker.js: one worker, one question at a time.
import type { Data } from './view'

export type Question =
  | { kind: 'start'; code: string }
  | { kind: 'view'; data: Data }
  | { kind: 'act'; name: string; data: Data; value: Data }

export interface AppWorker {
  ask(question: Question): Promise<Data>
  /** Ends it at once for the page. Settles when the system has ended it, which
   * can take seconds if the code is stuck. */
  end(why: Error): Promise<void>
}

/** Same limit as the worker's, in case the app got around that one. */
const MAX_SIZE = 262_144

export function openWorker(): AppWorker {
  // The worker holds a lock with this name for as long as it exists.
  const name = `app-${crypto.randomUUID()}`
  const worker = new Worker('/app-worker.js', { name })
  let waiting:
    { n: number; resolve: (answer: Data) => void; reject: (error: Error) => void } | undefined
  let count = 0
  let failed: Error | undefined

  const fail = (why: Error) => {
    failed ??= why
    worker.terminate()
    waiting?.reject(failed)
    waiting = undefined
  }
  worker.onmessage = ({ data }: MessageEvent<unknown>) => {
    const reply = (data ?? {}) as { n?: unknown; ok?: unknown; error?: unknown }
    if (!waiting || reply.n !== waiting.n) return
    const { resolve, reject } = waiting
    waiting = undefined
    if (typeof reply.ok !== 'string' || reply.ok.length > MAX_SIZE) {
      const why = typeof reply.error === 'string' ? reply.error.slice(0, 500) : 'The app failed.'
      return reject(new Error(why))
    }
    try {
      resolve(JSON.parse(reply.ok) as Data)
    } catch {
      reject(new Error('The app failed.'))
    }
  }
  worker.onerror = (event) => {
    event.preventDefault()
    fail(new Error('The app couldn’t run.'))
  }

  return {
    ask: (question) =>
      new Promise((resolve, reject) => {
        if (failed) throw failed
        const n = ++count
        worker.postMessage({ n, question })
        waiting = { n, resolve, reject }
      }),
    end: async (why) => {
      fail(why)
      await navigator.locks.request(name, () => undefined)
    },
  }
}
