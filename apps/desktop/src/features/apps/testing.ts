import { vi } from 'vitest'

type Sent = { n: number; question: { kind: string; [more: string]: unknown } }

/** A worker that answers when the test says so. It ends when the test releases it. */
export class FakeWorker {
  static all: FakeWorker[] = []
  static get last() {
    return FakeWorker.all.at(-1)!
  }
  sent: Sent[] = []
  terminate = vi.fn()
  onmessage?: (event: { data: unknown }) => void
  onerror?: (event: { preventDefault: () => void }) => void
  release!: () => void
  readonly gone = new Promise<void>((resolve) => (this.release = resolve))
  constructor(
    readonly address: string,
    readonly options: { name: string },
  ) {
    FakeWorker.all.push(this)
  }
  postMessage(message: Sent) {
    this.sent.push(structuredClone(message))
  }
  reply(data: unknown) {
    this.onmessage?.({ data })
  }
  /** Answers the last question. */
  answer(ok: unknown) {
    this.reply({ n: this.sent.at(-1)!.n, ok: JSON.stringify(ok) })
  }
}

export function stubWorkers() {
  FakeWorker.all = []
  vi.stubGlobal('Worker', FakeWorker)
  const request = async (name: string, then: () => unknown) => {
    await FakeWorker.all.find(({ options }) => options.name === name)?.gone
    return then()
  }
  vi.stubGlobal('navigator', { locks: { request } })
}
