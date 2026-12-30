// What the page asks of native code. The limits are tested in
// src-tauri/src/apps/, and e2e/apps.mjs runs real apps in the real worker.
import { beforeEach, expect, it, vi } from 'vitest'
import { AppStopped, startApp } from './runner'

const invokeBridge = vi.hoisted(() => vi.fn())
vi.mock('../../lib/tauri', () => ({ invokeBridge }))

let answers: Record<string, () => unknown>
beforeEach(() => {
  answers = {}
  invokeBridge.mockReset()
  invokeBridge.mockImplementation(async (command: string) => answers[command]?.())
})
const fail = (why: string, message: string) => () => {
  throw { why, message }
}
const calls = () => invokeBridge.mock.calls as [string, Record<string, unknown>][]

it('gives an app its data and brings back views and changes', async () => {
  const running = startApp('code')
  const [, { app }] = calls()[0]!
  answers.ask_app = () => '[{"text":"Two"}]'
  expect(await running.view({ votes: 2 })).toEqual([{ kind: 'text', text: 'Two', style: 'body' }])
  answers.ask_app = () => '[{"set":"votes"}]'
  expect(await running.act('vote', { votes: 2 }, 'tacos')).toEqual([{ set: 'votes' }])
  running.stop()
  await running.ready
  expect(calls()).toEqual([
    ['start_app', { app, code: 'code' }],
    ['ask_app', { app, question: { kind: 'view', data: { votes: 2 } } }],
    [
      'ask_app',
      { app, question: { kind: 'act', name: 'vote', data: { votes: 2 }, value: 'tacos' } },
    ],
    ['stop_app', { app }],
  ])
})

it('refuses a view that isn’t allowed', async () => {
  answers.ask_app = () => '[{"picture":"https://a.example/p.png"}]'
  await expect(startApp('code').view(null)).rejects.toThrow(
    'view[0] must be one text, button, row, column, person, table, tabs, earlier or scene.',
  )
})

it('says why an app was stopped', async () => {
  const app = startApp('code')
  answers.ask_app = fail('time', 'The app took too long.')
  const stopped = await app.view(null).catch((error: unknown) => error)
  expect(stopped).toBeInstanceOf(AppStopped)
  expect(stopped).toMatchObject({ why: 'time', message: 'The app took too long.' })
  answers.ask_app = fail('failed', 'No dice')
  const failed = await app.act('roll', null).catch((error: unknown) => error)
  expect(failed).not.toBeInstanceOf(AppStopped)
  expect(failed).toMatchObject({ message: 'No dice' })
})

it('fails everything asked of an app that couldn’t start', async () => {
  answers.start_app = fail('failed', 'The app never called app().')
  const app = startApp('1')
  await expect(app.view(null)).rejects.toThrow('The app never called app().')
  await expect(app.ready).rejects.toThrow('The app never called app().')
  app.stop()
  await vi.waitFor(() => expect(calls().at(-1)![0]).toBe('stop_app'))
  expect(calls().map(([command]) => command)).toEqual(['start_app', 'stop_app'])
})
