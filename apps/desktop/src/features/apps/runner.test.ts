// The page's side only. e2e/apps.mjs runs real apps in the real worker.
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { startApp } from './runner'

type Sent = { n: number; question: Record<string, unknown> }
class FakeWorker {
  static last: FakeWorker
  sent: Sent[] = []
  terminate = vi.fn()
  onmessage?: (event: { data: unknown }) => void
  onerror?: (event: { preventDefault: () => void }) => void
  constructor(readonly address: string) {
    FakeWorker.last = this
  }
  postMessage(message: Sent) {
    this.sent.push(structuredClone(message))
  }
  reply(data: unknown) {
    this.onmessage?.({ data })
  }
}
beforeEach(() => vi.stubGlobal('Worker', FakeWorker))
afterEach(() => vi.unstubAllGlobals())

const started = async () => {
  const app = startApp('code')
  const worker = FakeWorker.last
  worker.reply({ n: 1, ok: 'null' })
  await app.ready
  return { app, worker }
}

it('matches each answer to its question', async () => {
  const { app, worker } = await started()
  expect(worker.address).toBe('/app-worker.js')
  const view = app.view({ votes: 2 })
  const changes = app.act('vote', { votes: 2 }, 'tacos')
  expect(worker.sent.map(({ question }) => question)).toEqual([
    { kind: 'start', code: 'code' },
    { kind: 'view', data: { votes: 2 } },
    { kind: 'act', name: 'vote', data: { votes: 2 }, value: 'tacos' },
  ])
  worker.reply({ n: 3, ok: '[{"set":"votes"}]' })
  worker.reply({ n: 2, ok: '[{"text":"Two"}]' })
  expect(await view).toEqual([{ kind: 'text', text: 'Two', style: 'body' }])
  expect(await changes).toEqual([{ set: 'votes' }])
})

it('doesn’t trust what the worker sends', async () => {
  const { app, worker } = await started()
  const answers = [
    [{ ok: '{' }, 'The app failed.'],
    [{ ok: { text: 'not text' } }, 'The app failed.'],
    [{ ok: `"${'x'.repeat(262_144)}"` }, 'The app failed.'],
    [{ error: 'x'.repeat(9000) }, 'x'.repeat(500)],
    [
      { ok: '[{"picture":"https://a.example/p.png"}]' },
      'view[0] must be one text, button, row or column.',
    ],
  ] as const
  for (const [answer, message] of answers) {
    const view = app.view(null)
    worker.reply(null)
    worker.reply({ n: 99, ok: '[]' })
    worker.reply({ n: worker.sent.at(-1)!.n, ...answer })
    await expect(view).rejects.toThrow(new Error(message))
  }
})

it('answers everyone who waits when it stops, and stays stopped', async () => {
  const { app, worker } = await started()
  const view = app.view(null)
  app.stop()
  app.stop()
  await expect(view).rejects.toThrow('The app was stopped.')
  await expect(app.act('vote', null)).rejects.toThrow('The app was stopped.')
  expect(worker.terminate).toHaveBeenCalledOnce()
})

it('ends an app that can’t start', async () => {
  const app = startApp('oops(')
  const worker = FakeWorker.last
  worker.reply({ n: 1, error: 'Unexpected token' })
  await expect(app.ready).rejects.toThrow('Unexpected token')
  await expect(app.view(null)).rejects.toThrow('Unexpected token')
  expect(worker.terminate).toHaveBeenCalledOnce()

  const missing = startApp('')
  FakeWorker.last.onerror?.({ preventDefault: () => undefined })
  await expect(missing.ready).rejects.toThrow('The app couldn’t run.')
})
