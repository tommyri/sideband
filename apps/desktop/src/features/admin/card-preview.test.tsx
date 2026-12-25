import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { PostPreview } from '../../lib/generated/PostPreview'
import type { ServerView } from '../../lib/generated/ServerView'
import type { WebhookView } from '../../lib/generated/WebhookView'
import { invokeBridge } from '../../lib/tauri'
import { AdminMemory, AdminSection, type Status } from '../settings/adminSection'
import { examplePost, noteText, placeNotes, places } from './post-notes'
import { WebhookManager } from './WebhookManager'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => false }))

const row: WebhookView = {
  id: 'hook',
  channelId: 'text',
  name: 'Jellyfin',
  createdBy: 'own',
  createdAt: 1000,
  revokedAt: null,
  waiting: [],
}
const view = {
  ownUserId: 'own',
  canManageWebhooks: true,
  channels: [{ id: 'text', name: 'general', kind: 2 }],
  members: [],
} as unknown as ServerView
const card: PostPreview = {
  kind: 'shown',
  name: 'Jellyfin',
  content: 'Season 2 is ready',
  card: [{ kind: 'text', text: 'The Last Ferry', style: 'title' }],
  topic: null,
  group: null,
  changes: [],
}
const bad: PostPreview = {
  kind: 'problems',
  problems: [{ at: 'card[3].link', note: 'must start with https://' }],
}
let check: (post: string) => PostPreview | Promise<PostPreview>
let test: () => Promise<unknown>
const copied = vi.fn()
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
    },
  )
  Object.defineProperty(navigator, 'clipboard', {
    configurable: true,
    value: { writeText: copied.mockReset().mockResolvedValue(undefined) },
  })
  check = () => card
  test = async () => 'sent'
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command, args) => {
      if (command === 'webhook_page') return [row, { ...row, id: 'old', revokedAt: 2000 }]
      if (command === 'preview_webhook_post') return check((args as { post: string }).post)
      if (command === 'test_webhook_post') return test()
      return undefined
    })
})
afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

const memory = () => new Map<string, unknown>()
const app = (
  kept: Map<string, unknown>,
  report: (status: Status) => void = () => {},
  connected = true,
) => (
  <AdminSection value={report}>
    <AdminMemory value={kept}>
      <WebhookManager server="server" view={view} connected={connected} close={() => {}} />
    </AdminMemory>
  </AdminSection>
)
const field = () => screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'Post' })
const type = (value: string) => fireEvent.change(field(), { target: { value } })
const send = () => screen.getByRole('button', { name: 'Send a test to #general' })
const calls = (command: string) =>
  vi.mocked(invokeBridge).mock.calls.filter(([name]) => name === command)
async function open(kept = memory(), report?: (status: Status) => void) {
  const shown = render(app(kept, report))
  fireEvent.click(await screen.findByRole('button', { name: 'Preview a card from Jellyfin' }))
  return shown
}

it('finds the line of each value, also in a post that breaks off', () => {
  const at = places(examplePost)
  const line = (name: string) => examplePost.slice(0, at.get(name)).split('\n').length
  expect(line('content')).toBe(2)
  expect(line('card[0]')).toBe(4)
  expect(line('card[3].link')).toBe(8)
  expect(places('{"a\\"b": [1, {"c": null}], "d')).toEqual(
    new Map([
      ['a"b', 1],
      ['a"b[0]', 10],
      ['a"b[1]', 13],
      ['a"b[1].c', 14],
    ]),
  )
  for (const broken of ['', '{', '[', '"', '{"a"', '{"a":', '[1 2]', '{]', ','])
    expect(() => places(broken)).not.toThrow()
})

it('says what to fix in words, beside the right line', () => {
  const say = (at: string, note: string, text = examplePost) =>
    noteText(placeNotes(text, [{ at, note }]), 'problem')
  expect(say('card[3].link', 'must start with https://')).toBe(
    'Line 8: "link" must start with https://.',
  )
  // What is missing is pointed at through the part that lacks it.
  expect(say('card[0].alt', 'is required')).toBe('Line 4: "alt" is required.')
  expect(say('card[1]', 'unknown part "titel"')).toBe('Line 5: unknown part "titel".')
  expect(say('card', 'has 6 buttons. A card can have 5')).toBe(
    'Line 3: "card" has 6 buttons. A card can have 5.',
  )
  expect(say('content', 'is required next to a card', '{}')).toBe(
    '"content" is required next to a card.',
  )
  expect(say('body', 'is not valid JSON: trailing comma at line 2 column 9', '{\n"a": 1,}')).toBe(
    'Line 2: this is not valid JSON: trailing comma.',
  )
  expect(say('body', 'must be a JSON object', '1')).toBe('The post must be a JSON object.')
  expect(say('card[2]', 'shortened')).toBe('Line 6: this text is shortened to fit.')
  const two = placeNotes(examplePost, [
    { at: 'card[0]', note: 'unknown part' },
    { at: 'card[1]', note: 'unknown part' },
    { at: 'card[2]', note: 'unknown part' },
  ])
  expect(noteText(two, 'problem')).toBe('Line 4: unknown part. 2 more problems.')
})

it('previews without posting and offers nothing for a revoked webhook', async () => {
  await open()
  expect(screen.getAllByText('Preview a card')).toHaveLength(2)
  expect(document.querySelectorAll('[data-preview]')).toHaveLength(1)
  expect(screen.getByRole('heading', { name: 'Preview a card' })).toHaveFocus()
  expect(screen.getByText('Your card shows here.')).toBeInTheDocument()
  expect(send()).toBeDisabled()
  fireEvent.click(screen.getByRole('button', { name: 'Use an example' }))
  expect(field()).toHaveValue(examplePost)
  await screen.findByRole('group', { name: 'Card from Jellyfin' })
  expect(screen.getByRole('status')).toHaveTextContent('Nothing is sent while you edit.')
  expect(send()).toBeEnabled()
  expect(calls('preview_webhook_post').at(-1)![1]).toEqual({
    serverId: 'server',
    webhookId: 'hook',
    post: examplePost,
  })
  expect(calls('test_webhook_post')).toEqual([])
  const shown = document.querySelector('.card-preview-shown')
  expect(shown).toHaveAttribute('data-scheme', 'dark')
  fireEvent.click(screen.getByRole('button', { name: 'Light' }))
  expect(shown).toHaveAttribute('data-scheme', 'light')
  expect(document.documentElement).not.toHaveAttribute('data-theme')
  fireEvent.click(screen.getByRole('button', { name: 'Copy post' }))
  await screen.findByText('Post copied.')
  expect(copied).toHaveBeenCalledWith(examplePost)
})

it('keeps the last card that worked beside a problem', async () => {
  check = (post) => (post.includes('http://') ? bad : card)
  await open()
  type(examplePost)
  await screen.findByRole('group', { name: 'Card from Jellyfin' })
  type(examplePost.replace('https:', 'http:'))
  expect(send()).toBeDisabled()
  await screen.findByText('This is the last version that worked.')
  expect(screen.getByRole('status')).toHaveTextContent('Line 8: "link" must start with https://.')
  expect(field()).toBeInvalid()
  expect(document.querySelectorAll('.post-lines > [data-wrong]')).toHaveLength(1)
  expect(document.querySelector('.post-lines > [data-wrong]')).toHaveTextContent(/^8/)
  expect(send()).toBeDisabled()
  expect(screen.getByRole('button', { name: 'Copy post' })).toBeDisabled()
  type(examplePost)
  await waitFor(() => expect(send()).toBeEnabled())
  expect(screen.queryByText('This is the last version that worked.')).toBeNull()
})

it('sends a test once and says where it went', async () => {
  let done!: (value: unknown) => void
  test = () => new Promise((resolve) => (done = resolve))
  await open()
  type(examplePost)
  await waitFor(() => expect(send()).toBeEnabled())
  fireEvent.click(send())
  fireEvent.click(send())
  expect(screen.getByRole('status')).toHaveTextContent('Sending the test…')
  await act(async () => done('sent'))
  expect(screen.getByRole('status')).toHaveTextContent('Test sent to #general.')
  expect(screen.getByRole('button', { name: 'Open #general' })).toBeInTheDocument()
  expect(calls('test_webhook_post')).toHaveLength(1)
  type(examplePost + '\n')
  expect(screen.getByRole('status')).toHaveTextContent('Nothing is sent while you edit.')
})

it('says so when a test wasn’t sent, and when nobody knows', async () => {
  test = () => Promise.reject({ code: 'busy', message: 'Too many posts right now.' })
  await open()
  type(examplePost)
  await waitFor(() => expect(send()).toBeEnabled())
  fireEvent.click(send())
  await screen.findByText('The test wasn’t sent. Too many posts right now.')
  expect(screen.queryByRole('button', { name: 'Open #general' })).toBeNull()
  test = async () => 'unsure'
  fireEvent.click(send())
  await screen.findByText('The connection dropped. The test may have been sent.')
  expect(screen.getByRole('button', { name: 'Open #general' })).toBeInTheDocument()
  expect(calls('test_webhook_post')).toHaveLength(2)
})

it('keeps the post and the doubt when its section is left', async () => {
  test = () => new Promise(() => {})
  const kept = memory()
  const first = await open(kept)
  type(examplePost)
  await waitFor(() => expect(send()).toBeEnabled())
  fireEvent.click(send())
  first.unmount()
  render(app(kept))
  expect(field()).toHaveValue(examplePost)
  expect(screen.getByRole('status')).toHaveTextContent('The test may have been sent.')
  expect(calls('test_webhook_post')).toHaveLength(1)
})

it('keeps the post open and read-only offline, and checks it again before a test', async () => {
  const kept = memory()
  const report = vi.fn()
  const { rerender } = await open(kept, report)
  type('{"content": "Mine"}')
  await waitFor(() => expect(send()).toBeEnabled())
  rerender(app(kept, report, false))
  expect(field()).toHaveValue('{"content": "Mine"}')
  expect(field()).toHaveAttribute('readonly')
  expect(send()).toBeDisabled()
  expect(screen.getByRole('button', { name: 'Use an example' })).toBeDisabled()
  expect(report).toHaveBeenLastCalledWith(expect.objectContaining({ dirty: true, waiting: true }))
  let answer!: (value: PostPreview) => void
  check = () => new Promise((resolve) => (answer = resolve))
  const before = calls('preview_webhook_post').length
  rerender(app(kept, report))
  expect(field()).not.toHaveAttribute('readonly')
  await waitFor(() => expect(calls('preview_webhook_post')).toHaveLength(before + 1))
  expect(send()).toBeDisabled()
  await act(async () => answer(card))
  expect(send()).toBeEnabled()
  expect(calls('test_webhook_post')).toEqual([])
})

it('leaves the window free after a test is interrupted, and ignores its late answer', async () => {
  let refuse!: (error: unknown) => void
  test = () => new Promise((_, reject) => (refuse = reject))
  const kept = memory()
  const report = vi.fn()
  const { rerender } = await open(kept, report)
  type(examplePost)
  await waitFor(() => expect(send()).toBeEnabled())
  fireEvent.click(send())
  rerender(app(kept, report, false))
  rerender(app(kept, report))
  expect(screen.getByRole('status')).toHaveTextContent('The test may have been sent.')
  expect(report).toHaveBeenLastCalledWith(expect.objectContaining({ busy: false }))
  type(examplePost + '\n')
  await act(async () => refuse({ code: 'busy', message: 'Too late.' }))
  expect(screen.getByRole('status')).not.toHaveTextContent('Too late.')
  expect(calls('test_webhook_post')).toHaveLength(1)
})

it('removes a new URL behind the preview when the connection drops', async () => {
  const answers = vi.mocked(invokeBridge).getMockImplementation()!
  vi.mocked(invokeBridge).mockImplementation(async (command, args) =>
    command === 'create_server_webhook'
      ? { id: 'new', url: 'https://night.example/one-time' }
      : answers(command, args),
  )
  const kept = memory()
  const report = vi.fn()
  const { rerender } = render(app(kept, report))
  await screen.findByRole('button', { name: 'Preview a card from Jellyfin' })
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Deploys' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create webhook' }))
  await screen.findByDisplayValue('https://night.example/one-time')
  await waitFor(() =>
    expect(screen.getByRole('button', { name: 'Preview a card from Jellyfin' })).toBeEnabled(),
  )
  fireEvent.click(screen.getByRole('button', { name: 'Preview a card from Jellyfin' }))
  expect(report).toHaveBeenLastCalledWith(expect.objectContaining({ secret: true }))
  rerender(app(kept, report, false))
  expect(report).toHaveBeenLastCalledWith(expect.objectContaining({ secret: false }))
  await waitFor(() =>
    expect(screen.queryByDisplayValue('https://night.example/one-time')).toBeNull(),
  )
  rerender(app(kept, report))
  fireEvent.click(screen.getByRole('button', { name: 'Webhooks' }))
  await screen.findByText('The URL for Deploys is no longer shown.')
})

it('protects a changed post and returns to the row it came from', async () => {
  const report = vi.fn()
  const status = (dirty: boolean) => ({
    dirty,
    busy: false,
    secret: false,
    waiting: false,
    told: true,
  })
  await open(memory(), report)
  expect(report).toHaveBeenLastCalledWith(status(false))
  type('{"content": "Mine"}')
  expect(report).toHaveBeenLastCalledWith(status(true))
  await waitFor(() => expect(send()).toBeEnabled())
  fireEvent.click(send())
  await screen.findByText('Test sent to #general.')
  expect(report).toHaveBeenLastCalledWith(status(false))
  fireEvent.click(screen.getByRole('button', { name: 'Webhooks' }))
  const back = await screen.findByRole('button', { name: 'Preview a card from Jellyfin' })
  await waitFor(() => expect(back).toHaveFocus())
  fireEvent.click(back)
  expect(field()).toHaveValue('{"content": "Mine"}')
})

it('shows plain text for a post without a card, and what the server changed', async () => {
  check = () => ({
    ...card,
    kind: 'shown',
    card: [],
    changes: [{ at: 'card[1]', note: 'left out, empty' }],
  })
  await open()
  type(examplePost)
  await screen.findByText('Season 2 is ready')
  expect(screen.getByRole('status')).toHaveTextContent('Line 5: this is empty, so it’s left out.')
})

it('shows the line and the topic, with a Follow that does nothing', async () => {
  check = () => ({
    ...card,
    topic: 'The Last Ferry',
    group: { count: 1, label: 'new episodes', lines: ['1   Low water'] },
  })
  await open()
  type(examplePost)
  await screen.findByText('1 Low water')
  expect(screen.queryByText(/new episodes/)).toBeNull()
  expect(screen.getByText('Get notified about The Last Ferry')).toBeInTheDocument()
  vi.mocked(invokeBridge).mockClear()
  fireEvent.click(screen.getByRole('button', { name: 'Follow' }))
  expect(invokeBridge).not.toHaveBeenCalled()
})

it('shows Follow below plain text too', async () => {
  check = () => ({ ...card, card: [], topic: 'Backups' })
  await open()
  type(examplePost)
  await screen.findByText('Get notified about Backups')
  expect(screen.getByRole('button', { name: 'Follow' })).toBeInTheDocument()
})
