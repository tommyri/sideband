// The page's side only. e2e/apps.mjs runs real apps in the real worker.
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { FakeWorker, stubWorkers } from './testing'
import { openWorker } from './worker'

beforeEach(stubWorkers)
afterEach(() => vi.unstubAllGlobals())

it('matches an answer to its question', async () => {
  const app = openWorker()
  const worker = FakeWorker.last
  expect(worker.address).toBe('/app-worker.js')
  const answer = app.ask({ kind: 'view', data: { votes: 2 } })
  expect(worker.sent).toEqual([{ n: 1, question: { kind: 'view', data: { votes: 2 } } }])
  worker.reply({ n: 7, ok: '7' })
  worker.reply({ n: 1, ok: '1' })
  worker.reply({ n: 1, ok: '2' })
  expect(await answer).toBe(1)
})

it('doesn’t trust what the worker sends', async () => {
  const app = openWorker()
  const worker = FakeWorker.last
  for (const [answer, message] of [
    [{ ok: '{' }, 'The app failed.'],
    [{ ok: { text: 'not text' } }, 'The app failed.'],
    [{ ok: `"${'x'.repeat(262_144)}"` }, 'The app failed.'],
    [{ error: 'x'.repeat(9000) }, 'x'.repeat(500)],
  ] as const) {
    const asked = app.ask({ kind: 'view', data: null })
    worker.reply(null)
    worker.reply({ n: worker.sent.at(-1)!.n, ...answer })
    await expect(asked).rejects.toThrow(new Error(message))
  }
})

it('answers whoever waits when it ends, and says when it is really gone', async () => {
  const app = openWorker()
  const worker = FakeWorker.last
  const asked = app.ask({ kind: 'view', data: null })
  let gone = false
  const ended = app.end(new Error('Enough.')).then(() => (gone = true))
  await expect(asked).rejects.toThrow('Enough.')
  await expect(app.ask({ kind: 'view', data: null })).rejects.toThrow('Enough.')
  expect(worker.terminate).toHaveBeenCalled()
  expect(gone).toBe(false)
  worker.release()
  await ended
})

it('fails when its file can’t load', async () => {
  const app = openWorker()
  const asked = app.ask({ kind: 'start', code: '' })
  FakeWorker.last.onerror?.({ preventDefault: () => undefined })
  await expect(asked).rejects.toThrow('The app couldn’t run.')
})
