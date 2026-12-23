/* PROOF OF CONCEPT, never merged. Runs an app away from the page. An app that
   hangs is stopped and started again. */
/* eslint-disable @typescript-eslint/no-explicit-any */
export interface Reply {
  tree?: any
  moving?: boolean
  every?: number
  gone?: boolean
  changes?: any[]
  personal?: Record<string, any>
  value?: any
}
export class AppError extends Error {
  readonly at: string
  constructor(message: string, at = '') {
    super(message)
    this.at = at
  }
}
type Waiting = { ok: (r: Reply) => void; no: (e: Error) => void; timer: number }
class AppWorker {
  #worker!: Worker
  #n = 0
  #waiting = new Map<number, Waiting>()
  #over = false
  readonly hash: string
  constructor(hash: string) {
    this.hash = hash
    this.#start()
  }
  #start() {
    // The policy on this file allows one more script: this app's.
    this.#worker = new Worker(`/app-worker/starter.js?${this.hash}`)
    this.#worker.onmessage = ({ data }) => {
      const w = this.#waiting.get(data?.n)
      if (!w) return
      this.#waiting.delete(data.n)
      clearTimeout(w.timer)
      if (typeof data.json === 'string') w.ok(JSON.parse(data.json))
      else w.no(new AppError(String(data.error), String(data.at ?? '')))
    }
    this.#worker.onerror = () => this.#fail('The app couldn’t start.')
  }
  #fail(why: string) {
    for (const w of this.#waiting.values()) {
      clearTimeout(w.timer)
      w.no(new AppError(why))
    }
    this.#waiting.clear()
  }
  call(message: object): Promise<Reply> {
    return new Promise((ok, no) => {
      if (this.#over) return no(new AppError('The app was closed.'))
      const n = ++this.#n
      const timer = window.setTimeout(() => {
        this.#worker.terminate()
        this.#fail('The app took too long, so it was stopped.')
        this.#start()
      }, 3000)
      this.#waiting.set(n, { ok, no, timer })
      this.#worker.postMessage({ n, message })
    })
  }
  stop() {
    this.#over = true
    this.#worker.terminate()
    this.#fail('The app was closed.')
  }
}
export type { AppWorker }

// The sidebar line, chat cards and room of an app share one worker.
const running = new Map<string, { worker: AppWorker; users: number }>()
export function borrow(scope: string, hash: string) {
  const key = `${scope}|${hash}`
  let entry = running.get(key)
  if (!entry) running.set(key, (entry = { worker: new AppWorker(hash), users: 0 }))
  entry.users++
  const held = entry
  return {
    worker: held.worker,
    give() {
      if (--held.users > 0) return
      // Switching between views borrows it again at once.
      setTimeout(() => {
        if (held.users > 0 || running.get(key) !== held) return
        running.delete(key)
        held.worker.stop()
      }, 1000)
    },
  }
}

/** Turns a place in the built code into the author's own file and line. */
export function findLine(at: string, map: string | undefined): string {
  const spot = /app-worker\/[0-9a-f]+\.js:(\d+):(\d+)/.exec(at)
  if (!spot || !map) return ''
  const { mappings, sources } = JSON.parse(map) as { mappings: string; sources: string[] }
  const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
  let source = 0,
    line = 0,
    found = ''
  for (const [i, row] of mappings.split(';').entries()) {
    let column = 0
    for (const part of row.split(',')) {
      const numbers: number[] = []
      let value = 0,
        shift = 0
      for (const c of part) {
        const digit = letters.indexOf(c)
        value += (digit & 31) << shift
        if (digit & 32) shift += 5
        else {
          numbers.push(value & 1 ? -(value >> 1) : value >> 1)
          value = shift = 0
        }
      }
      if (!numbers.length) continue
      column += numbers[0]!
      if (numbers.length > 1) {
        source += numbers[1]!
        line += numbers[2]!
      }
      if (i + 1 === Number(spot[1]) && column < Number(spot[2]))
        found = `${sources[source]?.replace(/^(\.\.\/)+/, '')}:${line + 1}`
    }
    if (i + 1 >= Number(spot[1])) break
  }
  return found
}
