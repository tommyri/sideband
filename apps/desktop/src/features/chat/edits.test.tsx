import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'

// jsdom has no layout: show every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({
    count,
    getItemKey,
  }: {
    count: number
    getItemKey: (index: number) => string
  }) => ({
    scrollOffset: 0,
    scrollToEnd: () => {},
    scrollToIndex: () => {},
    getTotalSize: () => 0,
    getVirtualItems: () =>
      Array.from({ length: count }, (_, index) => ({ index, key: getItemKey(index), start: 0 })),
    measureElement: () => {},
    getVirtualItemForOffset: () => undefined,
  }),
}))
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../../lib/api', () => ({ sendMessage: vi.fn(async () => 'sent') }))
import { invokeBridge } from '../../lib/tauri'
import { sendMessage } from '../../lib/api'
import { Chat } from './Chat'
import { receiveChatEvent } from './api'

const message = (id: string, patch: Partial<BridgeMessage> = {}): BridgeMessage => ({
  deleted: false,
  id,
  channelId: 'c',
  authorId: 'owner',
  authorName: 'Owner',
  username: 'owner',
  content: `message ${id}`,
  replyTo: null,
  createdAt: Date.now(),
  editedAt: null,
  attachmentCount: 0,
  attachments: [],
  previews: [],
  ...patch,
})
let messages: BridgeMessage[] = []
let own = 'owner'
let save: (revision: number) => Promise<void> = async () => {}
let upload: { resolve: (id: string) => void; reject: (error: Error) => void }
// Drafts and edits last for the session, so every test has its own server.
let server = 's0'
let count = 0
beforeEach(() => {
  globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  } as unknown as typeof ResizeObserver
  server = `s${++count}`
  messages = [message('01'), message('02')]
  own = 'owner'
  save = async () => {}
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    if (command === 'chat_snapshot')
      return {
        messages,
        ownUserId: own,
        lastRead: '99',
        canSend: true,
        canManage: false,
        canAttach: true,
        start: true,
        latest: true,
      }
    if (command === 'attachment_transfer')
      return new Promise((resolve, reject) => {
        upload = { resolve, reject }
      })
    const action = (args as { action?: { kind: string; revision: number } } | undefined)?.action
    if (action?.kind === 'edit') return save(action.revision)
    return []
  })
})
afterEach(() => {
  cleanup()
  vi.clearAllMocks()
})

const chat = (channel = 'c', on = server) => (
  <Chat key={`${on}:${channel}`} server={on} channel={channel} name="general" connected />
)
const box = () => screen.getByRole('textbox', { name: 'Message' })
const type = (value: string) => fireEvent.change(box(), { target: { value } })
const row = async (text: string) =>
  (await screen.findByText(text)).closest<HTMLElement>('[role="listitem"]')!
const menu = async (text: string, item: string) => {
  fireEvent.click(within(await row(text)).getByRole('button', { name: 'More actions' }))
  fireEvent.click(screen.getByRole('menuitem', { name: item }))
}
const edit = (text: string) => menu(text, 'Edit')
const reply = async (text: string) =>
  fireEvent.click(within(await row(text)).getByRole('button', { name: 'Reply' }))
const actions = (kind: string) =>
  vi
    .mocked(invokeBridge)
    .mock.calls.map(([, args]) => (args as { action?: { kind: string } } | undefined)?.action)
    .filter((action) => action?.kind === kind)
async function refresh(next: BridgeMessage[]) {
  messages = next
  await act(async () =>
    receiveChatEvent({ serverId: server, occurredAtMs: 0, event: { kind: 'resynced' } }),
  )
}

it('keeps an unfinished edit across channels, apart from the draft of a new message', async () => {
  const { rerender } = render(chat())
  await row('message 01')
  type('a new message')
  await edit('message 01')
  expect(box()).toHaveValue('message 01')
  type('half an edit')
  rerender(chat('other'))
  await row('message 01')
  expect(box()).toHaveValue('')
  expect(screen.queryByText('Editing message')).toBeNull()
  rerender(chat())
  await row('message 01')
  expect(screen.getByText('Editing message')).toBeInTheDocument()
  expect(box()).toHaveValue('half an edit')
  fireEvent.click(screen.getByRole('button', { name: 'Save edit' }))
  await waitFor(() => expect(box()).toHaveValue('a new message'))
  expect(actions('edit')).toEqual([
    { kind: 'edit', message: '01', content: 'half an edit', selections: [], revision: 0 },
  ])
  // Once saved, the kept text is gone.
  await edit('message 01')
  expect(box()).toHaveValue('message 01')
})

it('keeps unfinished edits apart for each server and profile', async () => {
  const { rerender } = render(chat())
  await edit('message 01')
  type('mine here')
  rerender(chat('c', `${server}-other`))
  await row('message 01')
  expect(screen.queryByText('Editing message')).toBeNull()
  own = 'second-profile'
  rerender(<div />)
  rerender(chat())
  await row('message 01')
  await waitFor(() => expect(screen.queryByText('Editing message')).toBeNull())
  expect(box()).toHaveValue('')
  own = 'owner'
  rerender(<div />)
  rerender(chat())
  await waitFor(() => expect(box()).toHaveValue('mine here'))
})

it('brings back an edit that Reply set aside when that message is edited again', async () => {
  render(chat())
  await edit('message 01')
  type('half an edit')
  await reply('message 02')
  expect(screen.getByText('Replying to Owner')).toBeInTheDocument()
  expect(box()).toHaveValue('')
  type('the reply')
  fireEvent.click(screen.getByRole('button', { name: 'Send' }))
  await waitFor(() => expect(box()).toHaveValue(''))
  expect(sendMessage).toHaveBeenCalledWith(
    expect.objectContaining({ content: 'the reply', replyTo: '02' }),
  )
  await edit('message 01')
  expect(box()).toHaveValue('half an edit')
  // Editing another message sets it aside too, and cancelling discards only that one.
  await edit('message 02')
  expect(box()).toHaveValue('message 02')
  type('second edit')
  fireEvent.keyDown(box(), { key: 'Escape' })
  expect(box()).toHaveValue('')
  await edit('message 02')
  expect(box()).toHaveValue('message 02')
  await edit('message 01')
  expect(box()).toHaveValue('half an edit')
})

it('keeps the text when the message changed elsewhere, and saves after reopening the edit', async () => {
  render(chat())
  await edit('message 01')
  type('my version')
  await refresh([message('01', { content: 'from my phone', editedAt: 5 }), message('02')])
  save = async (revision) => {
    if (revision !== 5) throw { code: 'server_1', message: 'message changed, reopen the edit' }
  }
  fireEvent.click(screen.getByRole('button', { name: 'Save edit' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('message changed, reopen the edit')
  expect(box()).toHaveValue('my version')
  await edit('from my phone')
  expect(screen.queryByRole('alert')).toBeNull()
  expect(box()).toHaveValue('my version')
  fireEvent.click(screen.getByRole('button', { name: 'Save edit' }))
  await waitFor(() => expect(box()).toHaveValue(''))
  expect(actions('edit')).toHaveLength(2)
})

it('keeps the text when the message is deleted elsewhere, until the edit is cancelled', async () => {
  const { rerender } = render(chat())
  await edit('message 01')
  type('half an edit')
  await refresh([message('01', { deleted: true, content: '' }), message('02')])
  expect(box()).toHaveValue('half an edit')
  rerender(chat('other'))
  rerender(chat())
  await row('message 02')
  expect(box()).toHaveValue('half an edit')
  save = async () => {
    throw { code: 'server_5', message: 'unknown message' }
  }
  fireEvent.click(screen.getByRole('button', { name: 'Save edit' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('unknown message')
  expect(box()).toHaveValue('half an edit')
  fireEvent.click(screen.getByRole('button', { name: 'Cancel edit' }))
  expect(box()).toHaveValue('')
})

it('closes the edit of a message that you delete yourself', async () => {
  render(chat())
  await edit('message 01')
  type('half an edit')
  await menu('message 01', 'Delete')
  fireEvent.click(screen.getByRole('button', { name: 'Delete message' }))
  await waitFor(() => expect(screen.queryByText('Editing message')).toBeNull())
  expect(box()).toHaveValue('')
})

it('keeps the text but cannot save while a timeout removes the right to edit', async () => {
  const posting = (timeoutUntil: number | null) =>
    ({ timeoutUntil, slowUntil: null, reason: '', refresh: () => {} }) as never
  const at = (timeoutUntil: number | null) => (
    <Chat server={server} channel="c" name="general" connected posting={posting(timeoutUntil)} />
  )
  const { rerender } = render(at(null))
  await edit('message 01')
  type('half an edit')
  rerender(at(Date.now() + 60_000))
  expect(box()).toHaveValue('half an edit')
  expect(screen.getByRole('button', { name: 'Save edit' })).toBeDisabled()
  rerender(at(null))
  expect(box()).toHaveValue('half an edit')
  expect(screen.getByRole('button', { name: 'Save edit' })).toBeEnabled()
})

async function startUpload() {
  await row('message 01')
  const file = new File(['hello'], 'notes.txt', { type: 'text/plain' })
  Object.defineProperty(file, 'arrayBuffer', { value: async () => new ArrayBuffer(5) })
  await waitFor(() => expect(screen.getByRole('button', { name: 'Attach' })).toBeEnabled())
  fireEvent.change(screen.getByLabelText('Attach files'), { target: { files: [file] } })
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenCalledWith('attachment_transfer', expect.anything()),
  )
}
it.each([
  ['the Up arrow', '02', async () => void fireEvent.keyDown(box(), { key: 'ArrowUp' })],
  ['the menu', '01', () => edit('message 01')],
])('finishes an upload for the new message while %s starts an edit', async (_, id, start) => {
  render(chat())
  await startUpload()
  await start()
  expect(screen.getByText('Editing message')).toBeInTheDocument()
  expect(screen.queryByText(/notes.txt/)).toBeNull()
  // A waiting file does not make an empty edit valid.
  type('')
  expect(screen.getByRole('button', { name: 'Save edit' })).toBeDisabled()
  type('edited')
  await act(async () => upload.resolve('file-id'))
  fireEvent.click(screen.getByRole('button', { name: 'Save edit' }))
  await waitFor(() => expect(screen.getByText(/notes.txt/)).toBeInTheDocument())
  expect(actions('edit')).toEqual([
    { kind: 'edit', message: id, content: 'edited', selections: [], revision: 0 },
  ])
  expect(invokeBridge).not.toHaveBeenCalledWith('cancel_attachment', expect.anything())
  expect(screen.queryByText(/Upload interrupted/)).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Send' }))
  await waitFor(() =>
    expect(sendMessage).toHaveBeenCalledWith(
      expect.objectContaining({ content: '', attachmentIds: ['file-id'] }),
    ),
  )
})

it('keeps an upload running when the edit is cancelled first', async () => {
  render(chat())
  await startUpload()
  await edit('message 01')
  fireEvent.keyDown(box(), { key: 'Escape' })
  expect(screen.getByText(/notes.txt/)).toBeInTheDocument()
  expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled()
  await act(async () => upload.resolve('file-id'))
  expect(screen.getByRole('button', { name: 'Send' })).toBeEnabled()
})
