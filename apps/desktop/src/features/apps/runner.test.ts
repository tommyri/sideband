// The limits, with a clock and memory that the test decides. e2e/apps.mjs runs
// real apps in the real worker.
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { RunningApp } from './runner'
import { FakeWorker, stubWorkers } from './testing'

const MB = 1024 * 1024
let startApp: (code: string) => RunningApp
let looks: ((memory: number[]) => void)[]
let measured: boolean
const later = () => new Promise((resolve) => setTimeout(resolve))

vi.mock('../../lib/tauri', () => ({
  invokeBridge: (command: string, { wait }: { wait: number }) => {
    expect(command).toBe('watch_apps')
    if (!measured) return Promise.reject(new Error('no'))
    if (!wait) return Promise.resolve({ working: 2, memory: [100 * MB, 50 * MB] })
    return new Promise((resolve) => looks.push((memory) => resolve({ working: 2, memory })))
  },
}))
beforeEach(async () => {
  stubWorkers()
  looks = []
  measured = true
  vi.resetModules()
  ;({ startApp } = await import('./runner'))
})
afterEach(() => vi.unstubAllGlobals())

/** 50 ms go by, and the page then uses this much. */
const pass = async (times = 1, first = 100, second = 50) => {
  for (let i = 0; i < times; i++) {
    looks.shift()?.([first * MB, second * MB])
    await later()
  }
}
const open = async (code = 'code') => {
  const app = startApp(code)
  await later()
  const worker = FakeWorker.last
  worker.answer(null)
  await app.ready
  return { app, worker }
}
/** An app that is asked for a view. */
const busy = async (code?: string) => {
  const { app, worker } = await open(code)
  const view = app.view(null).catch((error: Error & { why?: string }) => error)
  await later()
  return { app, worker, view }
}
const kinds = (worker: FakeWorker) => worker.sent.map(({ question }) => question.kind)

it('gives an app its data and brings back views and changes', async () => {
  const { app, worker } = await open()
  const view = app.view({ votes: 2 })
  const changes = app.act('vote', { votes: 2 }, 'tacos')
  await later()
  // One at a time, so that the time of each can be told.
  expect(kinds(worker)).toEqual(['start', 'view'])
  worker.answer([{ text: 'Two' }])
  expect(await view).toEqual([{ kind: 'text', text: 'Two', style: 'body' }])
  await later()
  expect(worker.sent.at(-1)?.question).toEqual({
    kind: 'act',
    name: 'vote',
    data: { votes: 2 },
    value: 'tacos',
  })
  worker.answer([{ set: 'votes' }])
  expect(await changes).toEqual([{ set: 'votes' }])
  expect(FakeWorker.all).toHaveLength(1)
})

it('refuses a view that isn’t allowed', async () => {
  const { app, worker } = await open()
  const view = app.view(null)
  await later()
  worker.answer([{ picture: 'https://a.example/p.png' }])
  await expect(view).rejects.toThrow('view[0] must be one text, button, row or column.')
})

it('stops an app that takes longer than a second', async () => {
  const { app, worker, view } = await busy()
  await pass(20)
  expect(worker.terminate).not.toHaveBeenCalled()
  await pass()
  expect(await view).toMatchObject({ why: 'time', message: 'The app took too long.' })
  await expect(app.view(null)).rejects.toThrow('The app took too long.')
  expect(FakeWorker.all).toHaveLength(1)
})

it('counts the time again for each answer', async () => {
  const { app, worker } = await open()
  for (let i = 0; i < 4; i++) {
    const view = app.view(null)
    await later()
    await pass(19)
    worker.answer([])
    expect(await view).toEqual([])
  }
})

it('lets two apps work at once, and counts a stopped one until it is gone', async () => {
  const [first] = [await busy(), await busy()]
  const third = startApp('third')
  const fourth = startApp('fourth')
  await later()
  expect(FakeWorker.all).toHaveLength(2)
  first.app.stop()
  expect(await first.view).toMatchObject({ message: 'The app was stopped.' })
  await later()
  expect(FakeWorker.all).toHaveLength(2)
  first.worker.release()
  await later()
  expect(FakeWorker.last.sent[0]?.question).toEqual({ kind: 'start', code: 'third' })
  FakeWorker.last.answer(null)
  await third.ready
  await later()
  expect(FakeWorker.last.sent[0]?.question).toEqual({ kind: 'start', code: 'fourth' })
  fourth.stop()
  await expect(fourth.ready).rejects.toThrow('The app was stopped.')
})

it.each([
  ['in memory', 613, 50],
  ['charged for', 100, 563],
])('stops an app when much more is %s', async (_, first, second) => {
  const idle = await open()
  const { worker, view } = await busy()
  await pass(2, first - 1, second - 1)
  expect(worker.terminate).not.toHaveBeenCalled()
  await pass(1, first, second)
  expect(await view).toMatchObject({ why: 'memory', message: 'The app used too much memory.' })
  // The other one may have kept some of it. It starts afresh when it is needed.
  expect(idle.worker.terminate).toHaveBeenCalled()
  const again = idle.app.view(null)
  await later()
  expect(FakeWorker.all).toHaveLength(2)
  worker.release()
  idle.worker.release()
  await later()
  FakeWorker.last.answer(null)
  await later()
  expect(kinds(FakeWorker.last)).toEqual(['start', 'view'])
  // What is still there afterwards counts for nobody.
  await pass(3, first + 400, second + 400)
  FakeWorker.last.answer([])
  expect(await again).toEqual([])
})

it('starts quick apps afresh when memory was taken bit by bit, and stops nobody', async () => {
  const { app, worker } = await open()
  await pass(1, 700)
  expect(worker.terminate).toHaveBeenCalled()
  worker.release()
  const view = app.view(null)
  await later()
  FakeWorker.last.answer(null)
  await later()
  FakeWorker.last.answer([])
  expect(await view).toEqual([])
})

it('keeps 20 apps ready, and starts the others again when they are needed', async () => {
  const first = await open()
  const second = await open()
  for (let i = 0; i < 18; i++) await open()
  const view = first.app.view(null)
  await later()
  first.worker.answer([])
  await view
  expect(second.worker.terminate).not.toHaveBeenCalled()
  await open()
  expect(second.worker.terminate).toHaveBeenCalled()
  expect(first.worker.terminate).not.toHaveBeenCalled()
})

it('ends an app that can’t start', async () => {
  const app = startApp('oops(')
  await later()
  FakeWorker.last.reply({ n: 1, error: 'Unexpected token' })
  await expect(app.ready).rejects.toThrow('Unexpected token')
  await expect(app.view(null)).rejects.toThrow('Unexpected token')
  expect(FakeWorker.last.terminate).toHaveBeenCalled()
})

it('runs nothing that can’t be measured', async () => {
  measured = false
  const why = 'Apps can’t run here: Sideband couldn’t measure them.'
  await expect(startApp('code').ready).rejects.toThrow(why)
  expect(FakeWorker.all).toHaveLength(0)

  measured = true
  const { view } = await busy()
  measured = false
  await pass()
  expect(await view).toMatchObject({ message: why })
})
