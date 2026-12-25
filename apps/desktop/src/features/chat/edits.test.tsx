import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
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

describe('while a slow server saves an edit', () => {
  let answer: { resolve: () => void; reject: (error: unknown) => void }
  const slow = () =>
    new Promise<void>((resolve, reject) => {
      answer = { resolve, reject }
    })
  const saveSlowly = async (text: string) => {
    save = slow
    type(text)
    fireEvent.keyDown(box(), { key: 'Enter' })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Sending…' })).toBeDisabled())
  }
  const saved = () => act(async () => answer.resolve())
  const start = async () => {
    const view = render(chat())
    await edit('message 01')
    return view
  }

  it('keeps the edit open with text typed meanwhile, and saves that next', async () => {
    await start()
    const field = box()
    await saveSlowly('first')
    type('first and more')
    // Neither key does anything until the server has answered.
    fireEvent.keyDown(box(), { key: 'Enter' })
    fireEvent.keyDown(box(), { key: 'Escape' })
    await saved()
    expect(screen.getByText('Editing message')).toBeInTheDocument()
    expect(box()).toBe(field)
    expect(box()).toHaveValue('first and more')
    expect(actions('edit')).toHaveLength(1)
    await refresh([message('01', { content: 'first', editedAt: 7 }), message('02')])
    expect(box()).toBe(field)
    save = async () => {}
    fireEvent.keyDown(box(), { key: 'Enter' })
    await waitFor(() => expect(screen.queryByText('Editing message')).toBeNull())
    expect(box()).toHaveValue('')
    expect(actions('edit')).toEqual([
      expect.objectContaining({ message: '01', content: 'first', revision: 0 }),
      expect.objectContaining({ message: '01', content: 'first and more', revision: 7 }),
    ])
    expect(sendMessage).not.toHaveBeenCalled()
  })

  it('closes the edit when what was typed meanwhile was taken back', async () => {
    await start()
    await saveSlowly('first')
    type('first and more')
    type('first')
    await saved()
    expect(screen.queryByText('Editing message')).toBeNull()
    expect(box()).toHaveValue('')
  })

  it('stays open for text that an input method has not finished', async () => {
    const respond = vi.mocked(invokeBridge).getMockImplementation()!
    vi.mocked(invokeBridge).mockImplementation(async (command, args) =>
      command === 'get_emoji'
        ? { supported: true, current: true, emoji: [], limits: null, ceilings: null }
        : respond(command, args),
    )
    await start()
    await waitFor(() => expect(box()).toHaveClass('chat-draft'))
    save = slow
    const field = box()
    field.textContent = 'first'
    fireEvent.input(field)
    fireEvent.keyDown(field, { key: 'Enter' })
    await waitFor(() => expect(actions('edit')).toHaveLength(1))
    fireEvent.compositionStart(field)
    field.textContent = 'first 東京'
    fireEvent.input(field, { isComposing: true })
    await saved()
    expect(box()).toBe(field)
    expect(field.textContent).toBe('first 東京')
    fireEvent.compositionEnd(field)
    await refresh([message('01', { content: 'first', editedAt: 7 }), message('02')])
    save = async () => {}
    fireEvent.keyDown(field, { key: 'Enter' })
    await waitFor(() => expect(screen.queryByText('Editing message')).toBeNull())
    expect(actions('edit')[1]).toMatchObject({ content: 'first 東京', revision: 7 })
  })

  it('keeps a return to the original text, also when the edit is set aside', async () => {
    await start()
    await saveSlowly('first')
    type('message 01')
    await saved()
    expect(box()).toHaveValue('message 01')
    await refresh([message('01', { content: 'first', editedAt: 7 }), message('02')])
    await reply('message 02')
    await edit('first')
    expect(box()).toHaveValue('message 01')
  })

  it('keeps the whole edit when the save fails', async () => {
    await start()
    await saveSlowly('first')
    type('first and more')
    await act(async () => answer.reject({ code: 'timeout', message: 'No answer.' }))
    expect(screen.getByRole('alert')).toHaveTextContent('Your message is still here')
    expect(box()).toHaveValue('first and more')
    save = async () => {}
    fireEvent.keyDown(box(), { key: 'Enter' })
    await waitFor(() => expect(box()).toHaveValue(''))
    expect(actions('edit')[1]).toMatchObject({ content: 'first and more', revision: 0 })
  })

  it('still saves the newer text after you delete another message', async () => {
    await start()
    await saveSlowly('first')
    type('first and more')
    await saved()
    await refresh([message('01', { content: 'first', editedAt: 7 }), message('02')])
    save = async () => {}
    await menu('message 02', 'Delete')
    fireEvent.click(screen.getByRole('button', { name: 'Delete message' }))
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Delete message' })).toBeNull())
    expect(box()).toHaveValue('first and more')
    fireEvent.keyDown(box(), { key: 'Enter' })
    await waitFor(() => expect(screen.queryByText('Editing message')).toBeNull())
    expect(actions('edit')[1]).toMatchObject({ content: 'first and more', revision: 7 })
  })

  it('does not overwrite a change made elsewhere after the save', async () => {
    await start()
    await saveSlowly('first')
    type('first and more')
    await saved()
    await refresh([message('01', { content: 'from my phone', editedAt: 9 }), message('02')])
    save = async (revision) => {
      if (revision !== 9) throw { code: 'server_1', message: 'message changed, reopen the edit' }
    }
    fireEvent.keyDown(box(), { key: 'Enter' })
    expect(await screen.findByRole('alert')).toHaveTextContent('message changed, reopen the edit')
    expect(box()).toHaveValue('first and more')
    await edit('from my phone')
    fireEvent.keyDown(box(), { key: 'Enter' })
    await waitFor(() => expect(box()).toHaveValue(''))
  })

  it.each([
    ['saved', 'first and more'],
    ['refused', 'first and more'],
  ])('keeps the text with its message when it is %s in another channel', async (how, text) => {
    const { rerender } = await start()
    await saveSlowly('first')
    type(text)
    rerender(chat('other'))
    await row('message 01')
    await act(async () =>
      how === 'saved'
        ? answer.resolve()
        : answer.reject({ code: 'timeout', message: 'No answer.' }),
    )
    expect(box()).toHaveValue('')
    rerender(chat())
    await row('message 02')
    expect(screen.getByText('Editing message')).toBeInTheDocument()
    expect(box()).toHaveValue(text)
  })

  it('does not start a reply or another edit, which would move the text', async () => {
    await start()
    await saveSlowly('first')
    type('first and more')
    expect(within(await row('message 02')).getByRole('button', { name: 'Reply' })).toBeDisabled()
    fireEvent.click(within(await row('message 02')).getByRole('button', { name: 'More actions' }))
    const item = screen.getByRole('menuitem', { name: 'Edit' })
    fireEvent.click(item)
    await saved()
    expect(box()).toHaveValue('first and more')
    save = async () => {}
    fireEvent.keyDown(box(), { key: 'Enter' })
    await waitFor(() => expect(actions('edit')).toHaveLength(2))
    expect(actions('edit')[1]).toMatchObject({ message: '01' })
  })

  it('keeps the text when the message is deleted elsewhere', async () => {
    await start()
    await saveSlowly('first')
    type('first and more')
    await refresh([message('01', { deleted: true, content: '' }), message('02')])
    await act(async () => answer.reject({ code: 'server_5', message: 'unknown message' }))
    expect(screen.getByRole('alert')).toHaveTextContent('unknown message')
    expect(box()).toHaveValue('first and more')
    expect(sendMessage).not.toHaveBeenCalled()
  })

  it('stays closed when you delete the message yourself', async () => {
    await start()
    await saveSlowly('first')
    type('first and more')
    await menu('message 01', 'Delete')
    fireEvent.click(screen.getByRole('button', { name: 'Delete message' }))
    await waitFor(() => expect(screen.queryByText('Editing message')).toBeNull())
    type('a new message')
    await saved()
    expect(screen.queryByText('Editing message')).toBeNull()
    expect(box()).toHaveValue('a new message')
  })
})
