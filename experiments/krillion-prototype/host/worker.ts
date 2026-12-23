// Runs the app away from the page. A worker that hangs is stopped and restarted.
export interface Reply { tree?: any; gone?: boolean; changes?: any[]; discuss?: any; value?: any }
export class AppWorker {
  #worker!: Worker
  #n = 0
  #waiting = new Map<number, { ok: (r: Reply) => void; no: (e: Error) => void; timer: number }>()
  constructor(readonly version: number) { this.#start() }
  #start() {
    this.#worker = new Worker(`/app-worker/starter.js?v=${this.version}`)
    this.#worker.onmessage = ({ data }) => {
      const w = this.#waiting.get(data.n)
      if (!w) return
      this.#waiting.delete(data.n); clearTimeout(w.timer)
      if (typeof data.json === 'string') w.ok(JSON.parse(data.json)); else w.no(new Error(String(data.error)))
    }
  }
  call(message: object): Promise<Reply> {
    return new Promise((ok, no) => {
      const n = ++this.#n
      const timer = window.setTimeout(() => {
        this.#worker.terminate()
        for (const w of this.#waiting.values()) { clearTimeout(w.timer); w.no(new Error('The app took too long and was restarted.')) }
        this.#waiting.clear(); this.#start()
      }, 3000)
      this.#waiting.set(n, { ok, no, timer })
      this.#worker.postMessage({ n, message })
    })
  }
  stop() { this.#worker.terminate(); for (const w of this.#waiting.values()) clearTimeout(w.timer); this.#waiting.clear() }
}
