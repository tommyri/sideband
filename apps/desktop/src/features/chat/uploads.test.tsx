import '@testing-library/jest-dom/vitest'
import {
  act,
  cleanup,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
} from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../../lib/api', () => ({ sendMessage: vi.fn(async () => 'sent') }))
import { invokeBridge } from '../../lib/tauri'
import { sendMessage } from '../../lib/api'
import type { ServerSummary } from '../../lib/bindings'
import type { ServerView } from '../../lib/generated/ServerView'
import { conversationChanged } from '../../lib/view-revisions'
import { useAppStore } from '../../store/app-store'
import { useVoiceStore } from '../voice/store'
import { Composer } from './Composer'
import { draftKey } from './navigation'
import { hasUploadDraft, useUploads } from './useUploads'

const MiB = 1024 * 1024
function file(name = 'notes.txt', size = 5) {
  const value = new File(['hello'], name, { type: 'text/plain' })
  Object.defineProperties(value, {
    arrayBuffer: { value: async () => new TextEncoder().encode('hello').buffer },
    size: { value: size },
  })
  return value
}

type Transfer = {
  transfer: string
  server: string
  channel: string
  filename: string
  resolve: (id: string) => void
  reject: (error: Error) => void
}
let transfers: Transfer[] = []
const transfer = (name: string) => transfers.filter((item) => item.filename === name).at(-1)!
const started = () => transfers.map((item) => item.filename)
const cancelled = () =>
  vi
    .mocked(invokeBridge)
    .mock.calls.filter(([command]) => command === 'cancel_attachment')
    .map(([, args]) => transfers.find((item) => item.transfer === args!.transfer)?.filename)

// Uploads last for the session, so every test has its own server.
let server = ''
let count = 0
const summary = (patch: Partial<ServerSummary> = {}): ServerSummary => ({
  id: server,
  label: 'Night Shift',
  host: 'night.example',
  port: 443,
  httpsPort: 443,
  unread: 0,
  status: { kind: 'connected' },
  stamp: { serverId: server, accountId: 'me', generation: 1, sequence: 1, views: [] },
  ...patch,
})
const view = (patch: Record<string, unknown> = {}) =>
  ({
    ownUserId: 'me',
    channels: ['general', 'music', 'maps'].map((id) => ({ id, kind: 2, name: id })),
    directMessages: [{ id: 'dm' }],
    moreDirectMessages: false,
    members: [],
    participants: [],
    ...patch,
  }) as unknown as ServerView
const setServers = (...servers: ServerSummary[]) => act(() => useAppStore.setState({ servers }))
const setView = (next: ServerView) =>
  act(() => useVoiceStore.setState({ views: { [server]: next } }))

beforeEach(() => {
  server = `up${++count}`
  transfers = []
  useAppStore.setState({ servers: [summary()] })
  useVoiceStore.setState({ views: { [server]: view() } })
  vi.mocked(sendMessage).mockClear()
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command, args) => {
      if (command !== 'attachment_transfer') return undefined
      const request = args!.request as Omit<Transfer, 'resolve' | 'reject'>
      return new Promise((resolve, reject) => transfers.push({ ...request, resolve, reject }))
    })
})
afterEach(() => {
  cleanup()
  // Ends what the test left behind, as removing its server does.
  act(() => useAppStore.setState({ servers: [] }))
  vi.useRealTimers()
})

const key = (channel: string, on = server) => draftKey(on, 'me', channel)
const open = (channel: string, on = server) =>
  renderHook(() => useUploads(key(channel, on), on, channel))
async function leaveUploading(channel: string, ...files: File[]) {
  const shown = open(channel)
  act(() => shown.result.current.add(files))
  await waitFor(() => expect(started()).toContain(files[0]!.name))
  shown.unmount()
}
const composer = (channel: string, on = server) => (
  <Composer
    key={key(channel, on)}
    server={on}
    channel={channel}
    disabled={false}
    canAttach
    draftIdentity={key(channel, on)}
    target={null}
    cancel={() => {}}
    sent={() => {}}
  />
)
const attach = (...files: File[]) =>
  fireEvent.change(screen.getByLabelText('Attach files'), { target: { files } })

it('keeps uploading while another channel is open, in order and for its own channel', async () => {
  const first = open('general')
  act(() => first.result.current.add([file('one.txt'), file('two.txt')]))
  await waitFor(() => expect(started()).toEqual(['one.txt']))
  first.unmount()
  await act(async () => transfer('one.txt').resolve('id-one'))
  await waitFor(() => expect(started()).toEqual(['one.txt', 'two.txt']))

  const back = open('general')
  expect(back.result.current.items.map((item) => [item.file.name, item.status])).toEqual([
    ['one.txt', 'ready'],
    ['two.txt', 'uploading'],
  ])
  expect(back.result.current.ready).toBe(false)
  await act(async () => transfer('two.txt').resolve('id-two'))
  expect(back.result.current.items.map((item) => item.id)).toEqual(['id-one', 'id-two'])
  expect(back.result.current.ready).toBe(true)
  expect(transfers.every((item) => item.server === server && item.channel === 'general')).toBe(true)
  expect(cancelled()).toEqual([])
})

it('sends a file only in the channel and on the server it was attached to', async () => {
  const { rerender } = render(composer('general'))
  attach(file('general.txt'))
  await waitFor(() => expect(started()).toEqual(['general.txt']))
  rerender(composer('music'))
  expect(screen.queryByText(/general.txt/)).toBeNull()
  attach(file('music.txt'))
  await waitFor(() => expect(started()).toEqual(['general.txt', 'music.txt']))
  await act(async () => {
    transfer('general.txt').resolve('id-general')
    transfer('music.txt').resolve('id-music')
  })
  fireEvent.click(screen.getByRole('button', { name: 'Send' }))
  await waitFor(() => expect(screen.queryByText(/music.txt/)).toBeNull())
  rerender(composer('general', `${server}-other`))
  expect(screen.queryByText(/general.txt/)).toBeNull()
  expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled()
  rerender(composer('general'))
  expect(screen.getByText(/general.txt/)).toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Send' }))
  await waitFor(() => expect(screen.queryByText(/general.txt/)).toBeNull())
  expect(
    vi.mocked(sendMessage).mock.calls.map(([sent]) => [sent.channelId, sent.attachmentIds]),
  ).toEqual([
    ['music', ['id-music']],
    ['general', ['id-general']],
  ])
})

it('shows the error and Retry of an upload that failed while another channel was open', async () => {
  const { rerender } = render(composer('general'))
  attach(file())
  await waitFor(() => expect(started()).toHaveLength(1))
  rerender(composer('music'))
  await act(async () => transfer('notes.txt').reject(new Error('Too many transfers.')))
  rerender(composer('general'))
  expect(screen.getByText('Too many transfers.')).toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Retry upload' }))
  await waitFor(() => expect(started()).toHaveLength(2))
  await act(async () => transfer('notes.txt').resolve('again'))
  expect(screen.getByRole('button', { name: 'Send' })).toBeEnabled()
})

it('does not show an upload that finishes after its file was removed elsewhere', async () => {
  await leaveUploading('general', file())
  const back = open('general')
  act(() => back.result.current.remove(back.result.current.items[0]!.key))
  back.unmount()
  expect(cancelled()).toEqual(['notes.txt'])
  await act(async () => transfer('notes.txt').resolve('late'))
  expect(hasUploadDraft(key('general'))).toBe(false)
  expect(open('general').result.current.items).toEqual([])
})

const account = (accountId: string) => ({ ...summary().stamp!, accountId, generation: 2 })
it.each<[string, () => void]>([
  ['the server is removed', () => setServers()],
  [
    'the session ends',
    () => setServers(summary({ status: { kind: 'disconnected' }, stamp: undefined })),
  ],
  ['another profile connects', () => setServers(summary({ stamp: account('second') }))],
  ['another profile’s view arrives', () => setView(view({ ownUserId: 'second' }))],
  ['access is revoked', () => act(() => conversationChanged(server, 'general', true))],
  ['a reconnect finds the channel gone', () => setView(view({ channels: [] }))],
])('stops and forgets uploads when %s', async (_name, change) => {
  await leaveUploading('general', file('running.txt'), file('waiting.txt'))
  change()
  expect(cancelled()).toEqual(['running.txt'])
  expect(hasUploadDraft(key('general'))).toBe(false)
  await act(async () => transfer('running.txt').resolve('late'))
  expect(started()).toEqual(['running.txt'])
  expect(open('general').result.current.items).toEqual([])
})

it('stops only the uploads of the channel that was lost, also while it is shown', async () => {
  await leaveUploading('music', file('music.txt'))
  const shown = open('general')
  act(() => shown.result.current.add([file()]))
  await waitFor(() => expect(started()).toHaveLength(2))
  act(() => conversationChanged(server, 'general', true))
  expect(shown.result.current.items).toEqual([])
  expect(cancelled()).toEqual(['notes.txt'])
  expect(hasUploadDraft(key('music'))).toBe(true)
})

it('keeps uploads of an older direct message that is not listed yet after a reconnect', async () => {
  await leaveUploading('dm', file())
  setView(view({ directMessages: [], moreDirectMessages: true }))
  expect(hasUploadDraft(key('dm'))).toBe(true)
  setView(view({ directMessages: [] }))
  expect(hasUploadDraft(key('dm'))).toBe(false)
})

it('keeps uploading through a reconnect and offers Retry once the connection has failed', async () => {
  const shown = open('general')
  act(() => shown.result.current.add([file('one.txt'), file('two.txt')]))
  await waitFor(() => expect(started()).toEqual(['one.txt']))
  shown.unmount()
  setServers(summary({ status: { kind: 'reconnecting', attempt: 1, delayMs: 1000 } }))
  await act(async () => transfer('one.txt').resolve('id-one'))
  await waitFor(() => expect(started()).toEqual(['one.txt', 'two.txt']))
  expect(cancelled()).toEqual([])
  setServers(summary({ status: { kind: 'failed', message: 'No answer.' } }))
  expect(cancelled()).toEqual(['two.txt'])
  setServers(summary())
  const back = open('general')
  expect(back.result.current.items).toMatchObject([
    { status: 'ready', id: 'id-one' },
    { status: 'error', error: 'Upload interrupted. Retry to continue.' },
  ])
})

it('runs a few uploads at once and starts the open channel before the others', async () => {
  const names = ['a', 'b', 'c', 'd', 'e', 'f']
  setView(view({ channels: names.map((id) => ({ id, kind: 2, name: id })) }))
  for (const name of names) {
    const shown = open(name)
    act(() => shown.result.current.add([file(`${name}1`), file(`${name}2`)]))
    shown.unmount()
  }
  const five = ['a1', 'b1', 'c1', 'd1', 'e1']
  await waitFor(() => expect(started()).toEqual(five))
  await act(async () => transfer('a1').resolve('id'))
  expect(started()).toEqual(five)
  open('f')
  await waitFor(() => expect(started()).toEqual([...five, 'f1']))
  await act(async () => {
    transfer('b1').resolve('id')
    transfer('c1').resolve('id')
  })
  expect(started()).toHaveLength(6)
  await act(async () => transfer('d1').resolve('id'))
  await waitFor(() => expect(started()).toEqual([...five, 'f1', 'a2']))
})

it('lets go of the files left longest ago when they add up to more than 500 MiB', async () => {
  const ten = (name: string) => Array.from({ length: 10 }, (_, i) => file(name + i, 25 * MiB))
  await leaveUploading('general', ...ten('general'))
  await leaveUploading('music', ...ten('music'))
  // Coming back makes the first channel the most recent one.
  open('general').unmount()
  expect(cancelled()).toEqual([])
  await leaveUploading('maps', file())
  expect(hasUploadDraft(key('music'))).toBe(false)
  expect(cancelled()).toEqual(['music0'])
  expect(hasUploadDraft(key('general'))).toBe(true)
  expect(hasUploadDraft(key('maps'))).toBe(true)
})

it('keeps the unsent files of at most 20 channels nobody looks at', () => {
  const names = Array.from({ length: 22 }, (_, i) => `c${i}`)
  setView(view({ channels: names.map((id) => ({ id, kind: 2, name: id })) }))
  const shown = open('c0')
  act(() => shown.result.current.add([file()]))
  for (const name of names.slice(1)) {
    const other = open(name)
    act(() => other.result.current.add([file()]))
    other.unmount()
  }
  // The one on screen does not count.
  expect(names.filter((name) => !hasUploadDraft(key(name)))).toEqual(['c1'])
})

it('uploads a file again when the server no longer keeps the unsent copy', async () => {
  vi.useFakeTimers({ toFake: ['Date'] })
  await leaveUploading('general', file())
  await act(async () => transfer('notes.txt').resolve('first'))
  vi.setSystemTime(Date.now() + 50 * 60_000)
  const soon = open('general')
  expect(soon.result.current.items).toMatchObject([{ status: 'ready', id: 'first' }])
  soon.unmount()
  vi.setSystemTime(Date.now() + 10 * 60_000)
  const late = open('general')
  expect(late.result.current.ready).toBe(false)
  await waitFor(() => expect(started()).toHaveLength(2))
  await act(async () => transfer('notes.txt').resolve('second'))
  expect(late.result.current.items).toMatchObject([{ status: 'ready', id: 'second' }])
})
