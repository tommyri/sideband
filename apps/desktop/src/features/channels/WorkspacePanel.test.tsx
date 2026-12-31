import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { useState } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import type { ServerView } from '../../lib/generated/ServerView'
import { invokeBridge } from '../../lib/tauri'
import type { InstalledApp } from '../apps/installed'
import { PanelButtons, WorkspacePanel, type PanelKind } from './WorkspacePanel'
import { useVoiceStore } from '../voice/store'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../chat/navigation', () => ({ navigateMessage: vi.fn() }))
vi.mock('../apps/InstalledPlace', () => ({ InstalledPlace: () => <p>The owl</p> }))

const view = {
  ownUserId: 'user',
  members: [],
  directMessages: [],
  channels: [{ id: 'lobby', kind: 2, name: 'lobby' }],
} as unknown as ServerView
const pip: InstalledApp = {
  id: 'pip',
  name: 'Pip',
  places: ['beside', 'room'],
  code: '',
  data: {},
  save: async () => {},
}
function Harness({
  compact = false,
  connected = true,
  user = 'user',
  beside = false,
  mentions = 3,
} = {}) {
  const [panel, setPanel] = useState<PanelKind | null>(null)
  const [app, setApp] = useState(beside ? pip : undefined)
  const controls = { panel, setPanel, connected }
  return (
    <>
      <nav>
        <PanelButtons {...controls} roomChat pins unread mentions={mentions} />
      </nav>
      <WorkspacePanel
        {...controls}
        server="night"
        compact={compact}
        view={{ ...view, ownUserId: user }}
        members={<button>Mina</button>}
        roomChat={<p>Message history</p>}
        app={app}
        closeApp={() => setApp(undefined)}
      />
    </>
  )
}

const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
const toggle = (name: string) =>
  fireEvent.click(within(screen.getByRole('navigation')).getByRole('button', { name }))

afterEach(() => {
  cleanup()
  localStorage.clear()
  useVoiceStore.setState({ selected: {} })
})

it('shows one panel at a time, handles Escape after menus and restores focus', () => {
  render(<Harness />)
  const chat = screen.getByRole('button', { name: 'Room chat' })
  expect(chat).toHaveAccessibleDescription('Unread messages, 3 mentions')
  expect(chat).toHaveTextContent('3')
  click('Room chat')
  expect(screen.getByText('Message history')).toBeVisible()
  expect(chat).toHaveAttribute('aria-expanded', 'true')
  click('Members')
  expect(screen.queryByText('Message history')).toBeNull()
  expect(screen.getByRole('complementary', { name: 'Members' })).toBeVisible()
  expect(screen.getByRole('button', { name: 'Close members' })).toHaveFocus()
  const menu = document.createElement('dialog')
  menu.open = true
  document.body.append(menu)
  fireEvent.keyDown(menu, { key: 'Escape' })
  menu.remove()
  expect(screen.getByRole('button', { name: 'Mina' })).toBeVisible()
  fireEvent.keyDown(document, { key: 'Escape' })
  expect(screen.queryByRole('complementary')).toBeNull()
  expect(screen.getByRole('button', { name: 'Members' })).toHaveFocus()
  click('Search messages')
  expect(screen.getByLabelText('Search words')).toHaveFocus()
  click('Close search')
  expect(screen.getByRole('button', { name: 'Search messages' })).toHaveFocus()
})

it('keeps independent bounded panel widths and remembers the last roster position', () => {
  const { unmount } = render(<Harness />)
  click('Members')
  const list = screen.getByRole('button', { name: 'Mina' }).parentElement!
  fireEvent.scroll(list, { target: { scrollTop: 94 } })
  const resize = screen.getByRole('separator', { name: 'Members width' })
  fireEvent.keyDown(resize, { key: 'ArrowLeft' })
  expect(resize).toHaveAttribute('aria-valuenow', '324')
  click('Search messages')
  const search = screen.getByRole('separator', { name: 'Search width' })
  fireEvent.keyDown(search, { key: 'Home' })
  fireEvent.keyDown(search, { key: 'ArrowRight' })
  expect(search).toHaveAttribute('aria-valuenow', search.getAttribute('aria-valuemin'))
  click('Members')
  expect(screen.getByRole('button', { name: 'Mina' }).parentElement!.scrollTop).toBe(94)
  unmount()
  render(<Harness />)
  click('Members')
  expect(screen.getByRole('separator')).toHaveAttribute('aria-valuenow', '324')
  click('Search messages')
  expect(screen.getByRole('separator')).toHaveAttribute('aria-valuenow', '280')
})

it('restores compact results after a jump and keeps selection through a drawer change', async () => {
  useVoiceStore.setState({ selected: { night: 'lobby' } })
  vi.mocked(invokeBridge).mockResolvedValueOnce([
    {
      id: 'message',
      channelId: 'lobby',
      authorId: 'mina',
      authorName: 'Mina',
      excerpt: 'first',
      createdAt: '1000',
    },
  ])
  render(<Harness compact />)
  toggle('Search messages')
  expect(screen.queryByRole('separator')).toBeNull()
  fireEvent.change(screen.getByLabelText('Search words'), { target: { value: 'first' } })
  click('Search')
  const name = 'Jump to message by Mina'
  fireEvent.click(await screen.findByRole('button', { name }))
  expect(screen.queryByRole('complementary')).toBeNull()
  click('Back to results')
  const panel = within(screen.getByRole('complementary'))
  fireEvent.click(panel.getByRole('button', { name: 'Members' }))
  fireEvent.click(panel.getByRole('button', { name: 'Search messages' }))
  expect(panel.getByLabelText('Search words')).toHaveValue('first')
  expect(panel.getByRole('button', { name })).toHaveAttribute('aria-current', 'true')
})

it('clears search state on account switches and closes Search on connection loss', () => {
  const { rerender } = render(<Harness />)
  click('Search messages')
  fireEvent.change(screen.getByLabelText('Search words'), { target: { value: 'private' } })
  rerender(<Harness user="owen" />)
  expect(screen.getByLabelText('Search words')).toHaveValue('')
  rerender(<Harness connected={false} user="owen" />)
  expect(screen.queryByRole('complementary')).toBeNull()
  expect(screen.getByRole('button', { name: 'Search messages' })).toBeDisabled()
})

it.each([false, true])('keeps an app beside chat until it is closed, compact: %s', (compact) => {
  const { container } = render(<Harness beside compact={compact} />)
  // It was there from the start, so it takes no focus and covers nothing.
  expect(document.body).toHaveFocus()
  const app = screen.getByText('The owl')
  expect(screen.getByRole('complementary', { name: 'Pip' })).toContainElement(app)
  expect(container.querySelector('.workspace-panel-scrim')).toBeNull()
  fireEvent.keyDown(document, { key: 'Escape' })
  expect(app).toBeVisible()

  toggle('Members')
  expect(screen.getByRole('complementary', { name: 'Members' })).toBeVisible()
  expect(app).not.toBeVisible()
  fireEvent.keyDown(document, { key: 'Escape' })
  // The same one, still running.
  expect(screen.getByText('The owl')).toBe(app)
  expect(app).toBeVisible()
  expect(screen.queryByRole('button', { name: 'Open Pip’s room' })).toBeNull()
  click('Close Pip')
  expect(screen.queryByRole('complementary')).toBeNull()
})

it('marks unread room chat with a dot, not a made-up number', () => {
  render(<Harness mentions={0} />)
  const chat = screen.getByRole('button', { name: 'Room chat' })
  expect(chat).toHaveAccessibleDescription('Unread messages')
  expect(chat.querySelector('.unread-marker')).not.toBeNull()
  expect(chat).toHaveTextContent(/^\D*$/)
})
