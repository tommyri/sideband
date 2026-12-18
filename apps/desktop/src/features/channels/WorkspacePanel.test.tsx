import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { useState } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import type { ServerView } from '../../lib/generated/ServerView'
import { invokeBridge } from '../../lib/tauri'
import { PanelButtons, WorkspacePanel, type PanelKind } from './WorkspacePanel'
import { useVoiceStore } from '../voice/store'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../chat/navigation', () => ({ navigateMessage: vi.fn() }))

const view = {
  ownUserId: 'user',
  members: [],
  directMessages: [],
  channels: [{ id: 'lobby', kind: 2, name: 'lobby' }],
} as unknown as ServerView
function Harness({ compact = false, connected = true, user = 'user' } = {}) {
  const [panel, setPanel] = useState<PanelKind | null>(null)
  const controls = { panel, setPanel, connected }
  return (
    <>
      <nav>
        <PanelButtons {...controls} roomChat unread={3} />
      </nav>
      <WorkspacePanel
        {...controls}
        server="night"
        compact={compact}
        view={{ ...view, ownUserId: user }}
        members={<button>Mina</button>}
        roomChat={<p>Message history</p>}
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
  expect(chat).toHaveAccessibleDescription(/3 unread/)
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
