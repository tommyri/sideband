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
  reject: (error: unknown) => void
}
let transfers: Transfer[] = []
// Whether the shell has a connection. It can notice an outage, and its end,
// before the window hears of it.
let online = true
// The account the shell is signed in with. It can change before the window hears of it.
let signedIn = 'me'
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
  online = true
  signedIn = 'me'
  useAppStore.setState({ servers: [summary()] })
  useVoiceStore.setState({ views: { [server]: view() } })
  vi.mocked(sendMessage).mockClear()
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command, args) => {
      if (command !== 'attachment_transfer') return undefined
      if (!online) throw { code: 'disconnected', message: 'client is disconnected' }
      const { account, ...request } = args!.request as Omit<Transfer, 'resolve' | 'reject'> & {
        account?: string
      }
      if (account !== signedIn) throw { code: 'disconnected', message: 'Another account' }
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

const disconnect = () => {
  online = false
  setServers(summary({ status: { kind: 'disconnected' }, stamp: undefined }))
}
const reconnect = (patch: Partial<ServerSummary> = {}) => {
  setServers(summary({ status: { kind: 'connecting' }, stamp: undefined }))
  online = true
  setServers(summary(patch))
}

it('keeps files through a disconnect and uploads the rest after connecting again', async () => {
  await leaveUploading('general', file('one.txt'), file('two.txt'), file('three.txt'))
  await act(async () => transfer('one.txt').resolve('id-one'))
  await waitFor(() => expect(started()).toEqual(['one.txt', 'two.txt']))
  disconnect()
  expect(cancelled()).toEqual(['two.txt'])
  // What the old upload still says no longer counts.
  await act(async () => transfer('two.txt').reject(new Error('Transfer cancelled.')))
  expect(started()).toEqual(['one.txt', 'two.txt'])

  reconnect()
  await waitFor(() => expect(started()).toEqual(['one.txt', 'two.txt', 'two.txt']))
  await act(async () => transfer('two.txt').resolve('id-two'))
  await waitFor(() => expect(started()).toHaveLength(4))
  await act(async () => transfer('three.txt').resolve('id-three'))
  const { items } = open('general').result.current
  expect(items.map((item) => [item.file.name, item.id])).toEqual([
    ['one.txt', 'id-one'],
    ['two.txt', 'id-two'],
    ['three.txt', 'id-three'],
  ])
})

it.each<[string, () => void]>([
  ['another profile connects', () => reconnect({ stamp: account('second') })],
  ['the server is removed', () => setServers()],
  [
    'the channel is gone',
    () => {
      reconnect()
      setView(view({ channels: [] }))
    },
  ],
])('forgets files kept through a disconnect when %s', async (_name, change) => {
  await leaveUploading('general', file())
  await act(async () => transfer('notes.txt').resolve('id'))
  disconnect()
  expect(hasUploadDraft(key('general'))).toBe(true)
  change()
  expect(hasUploadDraft(key('general'))).toBe(false)
  expect(started()).toEqual(['notes.txt'])
})

it('uploads nothing as another account that connects before the window knows who it is', async () => {
  await leaveUploading('general', file())
  disconnect()
  online = true
  signedIn = 'second'
  setServers(summary({ stamp: undefined }))
  await act(() => new Promise((resolve) => setTimeout(resolve, 20)))
  expect(started()).toEqual(['notes.txt'])
  setServers(summary({ stamp: account('second') }))
  expect(hasUploadDraft(key('general'))).toBe(false)
  expect(started()).toEqual(['notes.txt'])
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

const setConnection = (kind: 'connected' | 'reconnecting' | 'failed') => {
  online = kind === 'connected'
  setServers(summary({ status: { kind, attempt: 1, delayMs: 1, message: '' } as never }))
}
async function attachThree() {
  const shown = open('general')
  act(() => shown.result.current.add([file('one.txt'), file('two.txt'), file('three.txt')]))
  await waitFor(() => expect(started()).toEqual(['one.txt']))
  return shown
}

it('holds waiting files until a reconnect is over, also when a running upload fails', async () => {
  const shown = await attachThree()
  shown.unmount()
  setConnection('reconnecting')
  expect(cancelled()).toEqual([])
  await act(async () => transfer('one.txt').reject(new Error('The transfer failed.')))
  const back = open('general')
  const states = () => back.result.current.items.map((item) => item.status)
  expect(states()).toEqual(['error', 'reading', 'reading'])
  setConnection('connected')
  await waitFor(() => expect(started()).toEqual(['one.txt', 'two.txt']))
  await act(async () => transfer('two.txt').resolve('id-two'))
  await waitFor(() => expect(states()).toEqual(['error', 'ready', 'uploading']))
})

it('waits when the shell refuses an upload before the window hears of the outage', async () => {
  const { result } = await attachThree()
  online = false
  await act(async () => transfer('one.txt').resolve('id-one'))
  const calls = () =>
    vi.mocked(invokeBridge).mock.calls.filter(([c]) => c === 'attachment_transfer').length
  await waitFor(() => expect(calls()).toBe(2))
  await act(() => new Promise((resolve) => setTimeout(resolve, 20)))
  expect(calls()).toBe(2)
  expect(result.current.items.map((item) => item.status)).toEqual(['ready', 'reading', 'reading'])
  setConnection('reconnecting')
  setConnection('connected')
  await waitFor(() => expect(started()).toEqual(['one.txt', 'two.txt']))
})

it('offers Retry for unfinished uploads once the connection has failed', async () => {
  const { result } = await attachThree()
  await act(async () => transfer('one.txt').resolve('id-one'))
  await waitFor(() => expect(started()).toEqual(['one.txt', 'two.txt']))
  setConnection('failed')
  expect(cancelled()).toEqual(['two.txt'])
  const interrupted = { status: 'error', error: 'Upload interrupted. Retry to continue.' }
  expect(result.current.items).toMatchObject([
    { status: 'ready', id: 'id-one' },
    interrupted,
    interrupted,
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

it('never drops a file because of how much is attached in other channels', async () => {
  const names = Array.from({ length: 25 }, (_, i) => `c${i}`)
  setView(view({ channels: names.map((id) => ({ id, kind: 2, name: id })) }))
  for (const name of names) {
    const shown = open(name)
    act(() =>
      shown.result.current.add(Array.from({ length: 10 }, (_, i) => file(name + i, 25 * MiB))),
    )
    shown.unmount()
  }
  await waitFor(() => expect(started()).toHaveLength(5))
  expect(cancelled()).toEqual([])
  for (const name of names) expect(open(name).result.current.items).toHaveLength(10)
})

const later = (minutes: number) => vi.setSystemTime(Date.now() + minutes * 60_000)
const send = () => fireEvent.click(screen.getByRole('button', { name: 'Send' }))
const sentWith = () =>
  vi.mocked(sendMessage).mock.calls.map(([sent]) => [sent.attachmentIds, sent.nonce])
const refusal = { code: 'server_3', message: 'unknown attachment' }
async function attachReady(id = 'first') {
  vi.useFakeTimers({ toFake: ['Date'] })
  const shown = render(composer('general'))
  attach(file())
  await waitFor(() => expect(started()).toHaveLength(1))
  await act(async () => transfer('notes.txt').resolve(id))
  return shown
}

it('uploads a file again when the server no longer keeps the unsent copy', async () => {
  vi.useFakeTimers({ toFake: ['Date'] })
  await leaveUploading('general', file())
  await act(async () => transfer('notes.txt').resolve('first'))
  later(50)
  const soon = open('general')
  expect(soon.result.current.items).toMatchObject([{ status: 'ready', id: 'first' }])
  soon.unmount()
  later(10)
  const late = open('general')
  expect(late.result.current.ready).toBe(false)
  await waitFor(() => expect(started()).toHaveLength(2))
  await act(async () => transfer('notes.txt').resolve('second'))
  expect(late.result.current.items).toMatchObject([{ status: 'ready', id: 'second' }])
})

it('uploads a file that expired in the open channel again before it is sent', async () => {
  await attachReady()
  later(60)
  send()
  await waitFor(() => expect(started()).toHaveLength(2))
  expect(sendMessage).not.toHaveBeenCalled()
  expect(screen.getByText('Uploading…')).toBeInTheDocument()
  await act(async () => transfer('notes.txt').resolve('second'))
  await waitFor(() => expect(screen.queryByText(/notes.txt/)).toBeNull())
  expect(sentWith().map(([ids]) => ids)).toEqual([['second']])
})

it('sends nothing and offers Retry when an expired file cannot be uploaded again', async () => {
  await attachReady()
  later(60)
  send()
  await waitFor(() => expect(started()).toHaveLength(2))
  await act(async () => transfer('notes.txt').reject(new Error('Too many transfers.')))
  expect(await screen.findByRole('button', { name: 'Retry upload' })).toBeEnabled()
  expect(screen.getByRole('alert')).toHaveTextContent('Too many transfers.')
  expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled()
  expect(sendMessage).not.toHaveBeenCalled()
})

it('does not send by itself after a disconnect that came while a file was uploaded again', async () => {
  const shown = await attachReady()
  later(60)
  send()
  await waitFor(() => expect(started()).toHaveLength(2))
  disconnect()
  // The file waits by itself, so there is nothing to retry.
  expect(await screen.findByRole('alert')).toHaveTextContent(
    'You were disconnected. Your message is still here; retry when ready.',
  )
  shown.unmount()
  reconnect()
  await waitFor(() => expect(started()).toHaveLength(3))
  await act(async () => transfer('notes.txt').resolve('second'))
  await act(() => new Promise((resolve) => setTimeout(resolve, 20)))
  expect(sendMessage).not.toHaveBeenCalled()
  render(composer('general'))
  send()
  await waitFor(() => expect(sentWith().map(([ids]) => ids)).toEqual([['second']]))
})

it('uploads a file again when the server says that it is gone', async () => {
  await attachReady()
  vi.mocked(sendMessage).mockRejectedValueOnce(refusal)
  send()
  await waitFor(() => expect(started()).toHaveLength(2))
  await act(async () => transfer('notes.txt').resolve('second'))
  await waitFor(() => expect(screen.queryByText(/notes.txt/)).toBeNull())
  const [first, second] = sentWith()
  expect([first![0], second![0]]).toEqual([['first'], ['second']])
  // The same post, so the server still recognizes it if it did arrive.
  expect(second![1]).toBe(first![1])
})

// The server recognizes a repeated post for five minutes only. After that, the
// file it already took is what keeps the message from being posted twice.
it('asks about a post whose answer was lost before uploading its file again', async () => {
  const { rerender } = await attachReady()
  vi.mocked(sendMessage).mockRejectedValueOnce({ code: 'disconnected', message: 'Lost.' })
  send()
  await screen.findByText(/Lost\./)
  rerender(composer('music'))
  later(60)
  rerender(composer('general'))
  expect(started()).toHaveLength(1)
  vi.mocked(sendMessage).mockRejectedValueOnce({
    code: 'server_4',
    message: 'attachment is already used',
  })
  send()
  await screen.findByText(/attachment is already used/)
  expect(started()).toHaveLength(1)
  vi.mocked(sendMessage).mockRejectedValueOnce(refusal)
  send()
  await waitFor(() => expect(started()).toHaveLength(2))
  await act(async () => transfer('notes.txt').resolve('second'))
  await waitFor(() => expect(screen.queryByText(/notes.txt/)).toBeNull())
  expect(sentWith().map(([ids]) => ids)).toEqual([['first'], ['first'], ['first'], ['second']])
  expect(new Set(sentWith().map(([, nonce]) => nonce)).size).toBe(1)
})
