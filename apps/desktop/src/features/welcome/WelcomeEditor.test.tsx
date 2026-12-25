import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import type { ServerView } from '../../lib/generated/ServerView'
import { invokeBridge } from '../../lib/tauri'
import type { Page, Publication } from './model'
import { WelcomeEditor } from './WelcomeEditor'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => false }))

const page: Page = {
  accent: 'mint',
  greeting: 'Welcome',
  cover: null,
  announcement: null,
  shortcuts: [],
  sections: { rules: { kind: 'text', body: 'Be kind' } },
  order: ['introduction', 'announcement', 'shortcuts', 'rules'],
}
const server = { id: 'a', label: 'Night Shift', status: { kind: 'connected' } } as ServerSummary
const view = { ownUserId: 'own', channels: [], members: [] } as unknown as ServerView
let current: Publication
let updates: { action: string; revision: string; page?: Page }[]
/** What the server does with an update: null leaves it without an answer. */
let answer: 'publish' | 'lost' | 'unsent'

beforeEach(() => {
  current = {
    revision: '1',
    page,
    author: null,
    coverImage: null,
    change: null,
    fieldChanges: [],
  }
  updates = []
  answer = 'publish'
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command, args) => {
      if (command !== 'welcome_page') return undefined
      const { update } = args as { update: (typeof updates)[number] | null }
      if (update) {
        updates.push(update)
        if (answer !== 'unsent')
          current = { ...current, revision: current.revision + '1', page: update.page! }
        if (answer !== 'publish') return new Promise(() => {})
      }
      return structuredClone(current)
    })
})
afterEach(cleanup)

const editor = (connected: boolean) => (
  <WelcomeEditor server={server} view={view} connected={connected} close={() => {}} />
)
const greeting = () => screen.getByLabelText('Greeting')
const button = (name: string) => screen.getByRole('button', { name })
async function mount() {
  const ui = render(editor(true))
  fireEvent.change(await screen.findByLabelText('Greeting'), { target: { value: 'Hello again' } })
  return ui
}

it('stays readable but not editable while offline, and publishes only when asked', async () => {
  const ui = await mount()
  ui.rerender(editor(false))
  expect(greeting()).toHaveValue('Hello again')
  expect(greeting()).toHaveAttribute('readonly')
  expect(screen.getByRole('button', { name: /^Bold/ })).toBeDisabled()
  fireEvent.keyDown(greeting(), { key: 'b', ctrlKey: true })
  expect(greeting()).toHaveValue('Hello again')
  for (const name of ['Choose image', 'Reset to default', 'Publish'])
    expect(button(name)).toBeDisabled()
  expect(button('Preview')).toBeEnabled()
  fireEvent.click(screen.getByRole('tab', { name: 'Layout' }))
  expect(button('Edit Text')).toBeDisabled()
  fireEvent.click(screen.getByRole('tab', { name: 'Greeting and cover' }))
  ui.rerender(editor(true))
  expect(button('Publish')).toBeDisabled()
  await waitFor(() => expect(button('Publish')).toBeEnabled())
  expect(updates).toHaveLength(0)
  fireEvent.click(button('Publish'))
  await screen.findByText('Published')
  expect(updates).toMatchObject([{ action: 'publish', page: { greeting: 'Hello again' } }])
})

it.each([
  ['lost', 'Published'],
  ['unsent', 'Couldn’t save. Your changes are still here.'],
] as const)('checks an interrupted publish against the server (%s)', async (kind, text) => {
  answer = kind
  const ui = await mount()
  fireEvent.click(button('Publish'))
  await waitFor(() => expect(updates).toHaveLength(1))
  ui.rerender(editor(false))
  expect(screen.getByRole('alert')).toHaveTextContent('Your changes may have been saved.')
  expect(screen.queryByText('Published')).toBeNull()
  ui.rerender(editor(true))
  await screen.findByText(text)
  expect(greeting()).toHaveValue('Hello again')
  expect(updates).toHaveLength(1)
})

it('asks for a review when someone else published meanwhile', async () => {
  answer = 'unsent'
  const ui = await mount()
  fireEvent.click(button('Publish'))
  await waitFor(() => expect(updates).toHaveLength(1))
  ui.rerender(editor(false))
  current = { ...current, revision: '2', page: { ...page, greeting: 'From Mina' } }
  ui.rerender(editor(true))
  await waitFor(() => expect(button('Review changes')).toBeEnabled())
  expect(greeting()).toHaveValue('Hello again')
  expect(button('Publish')).toBeDisabled()
})

it('keeps an open section form and lets it be applied after reconnecting', async () => {
  const ui = await mount()
  fireEvent.click(screen.getByRole('tab', { name: 'Layout' }))
  fireEvent.click(button('Edit Text'))
  const form = () => screen.getByRole('dialog', { name: /Text/ })
  const text = () => within(form()).getByRole('textbox')
  fireEvent.change(text(), { target: { value: 'Be kind, always' } })
  ui.rerender(editor(false))
  expect(text()).toHaveValue('Be kind, always')
  expect(text()).toHaveAttribute('readonly')
  expect(within(form()).getByRole('button', { name: 'Apply to draft' })).toBeDisabled()
  ui.rerender(editor(true))
  await waitFor(() =>
    expect(within(form()).getByRole('button', { name: 'Apply to draft' })).toBeEnabled(),
  )
  fireEvent.click(within(form()).getByRole('button', { name: 'Apply to draft' }))
  fireEvent.click(button('Publish'))
  await waitFor(() => expect(updates).toHaveLength(1))
  expect(updates[0]!.page!.sections['rules']).toEqual({ kind: 'text', body: 'Be kind, always' })
})
