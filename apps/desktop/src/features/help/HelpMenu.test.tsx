import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { HelpMenu } from './HelpMenu'
import { invokeBridge } from '../../lib/tauri'
import { useSettings } from '../settings/navigation'
import { useAppStore } from '../../store/app-store'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))

let profile: string | null = null
let identity: Record<string, unknown> = { commit: 'unknown', dirty: true }
const testsOpened = vi.fn()

beforeEach(() => {
  profile = null
  identity = { commit: 'unknown', dirty: true }
  useSettings.setState({ route: null })
  useAppStore.setState({ connectOpen: false })
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'get_local_profile') return profile
    if (command === 'test_build_identity') return identity
    if (command === 'open_chat_link' || command === 'open_problem_report') return undefined
    throw new Error(`Unexpected ${command}`)
  })
})
afterEach(() => {
  cleanup()
  vi.clearAllMocks()
})

function openMenu(running = false) {
  render(<HelpMenu guidedTests={{ running, open: testsOpened }} />)
  fireEvent.click(screen.getByRole('button', { name: 'Help' }))
  return screen.getByRole('menu', { name: 'Help' })
}

it('puts member help first and guided tests under a separate testing label', () => {
  const menu = openMenu()
  const help = within(menu).getByRole('group', { name: 'Get help' })
  expect(
    within(help)
      .getAllByRole('menuitem')
      .map((item) => item.textContent),
  ).toEqual([
    'Join a server',
    'Fix my microphone',
    'Link another computer',
    'User guide',
    'Report a problem',
  ])
  const testing = within(menu).getByRole('group', { name: 'Testing' })
  expect(testing).toHaveClass('menu-divider')
  expect(within(testing).getByRole('menuitem')).toHaveTextContent('Guided voice tests')
  expect(within(menu).getByRole('menuitem', { name: 'Join a server' })).toHaveFocus()
})

it('keeps the running state on the guided tests item', () => {
  const menu = openMenu(true)
  fireEvent.click(within(menu).getByRole('menuitem', { name: 'Guided voice tests · running' }))
  expect(testsOpened).toHaveBeenCalledOnce()
})

it('moves through every item by keyboard without stopping on the headings', () => {
  render(<HelpMenu guidedTests={{ running: false, open: testsOpened }} />)
  const trigger = screen.getByRole('button', { name: 'Help' })
  fireEvent.keyDown(trigger, { key: 'ArrowUp' })
  const menu = screen.getByRole('menu', { name: 'Help' })
  expect(within(menu).getByRole('menuitem', { name: 'Guided voice tests' })).toHaveFocus()
  fireEvent.keyDown(menu, { key: 'ArrowDown' })
  expect(within(menu).getByRole('menuitem', { name: 'Join a server' })).toHaveFocus()
  fireEvent.keyDown(menu, { key: 'End' })
  fireEvent.keyDown(menu, { key: 'ArrowUp' })
  expect(within(menu).getByRole('menuitem', { name: 'Report a problem' })).toHaveFocus()
  fireEvent.keyDown(menu, { key: 'Escape' })
  expect(screen.queryByRole('menu')).not.toBeInTheDocument()
  expect(trigger).toHaveFocus()
})

it('opens a report without disturbing the active guided test', () => {
  const menu = openMenu(true)
  fireEvent.click(within(menu).getByRole('menuitem', { name: 'Report a problem' }))
  expect(invokeBridge).toHaveBeenCalledWith('open_problem_report')
  expect(testsOpened).not.toHaveBeenCalled()
  expect(screen.getByRole('button', { name: 'Help' })).toHaveFocus()
})

it('opens Add server for Join a server', () => {
  fireEvent.click(within(openMenu()).getByRole('menuitem', { name: 'Join a server' }))
  expect(useAppStore.getState().connectOpen).toBe(true)
})

it('opens audio settings at the microphone for Fix my microphone', () => {
  fireEvent.click(within(openMenu()).getByRole('menuitem', { name: 'Fix my microphone' }))
  expect(useSettings.getState().route).toEqual({ section: 'audio', audioFocus: 'microphone' })
})

it('links this computer when there is no profile yet', async () => {
  fireEvent.click(within(openMenu()).getByRole('menuitem', { name: 'Link another computer' }))
  await waitFor(() =>
    expect(useSettings.getState().route).toEqual({ section: 'profile', profileSection: 'join' }),
  )
})

it('creates a link from this computer when it already has a profile', async () => {
  profile = 'Tommy'
  fireEvent.click(within(openMenu()).getByRole('menuitem', { name: 'Link another computer' }))
  await waitFor(() =>
    expect(useSettings.getState().route).toEqual({ section: 'profile', profileSection: 'pair' }),
  )
})

it('opens the user guide for the installed revision', async () => {
  identity = {
    commit: '8ffe90a1b2c3d4e5f60718293a4b5c6d7e8f9012',
    dirty: false,
    origin: 'github-actions',
  }
  fireEvent.click(within(openMenu()).getByRole('menuitem', { name: 'User guide' }))
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenCalledWith('open_chat_link', {
      url: 'https://github.com/tommyri/sideband/blob/8ffe90a1b2c3d4e5f60718293a4b5c6d7e8f9012/docs/user-guide.md',
    }),
  )
})

it('opens the current user guide for a clean local build', async () => {
  identity = { commit: '8ffe90a1b2c3d4e5f60718293a4b5c6d7e8f9012', dirty: false, origin: 'local' }
  fireEvent.click(within(openMenu()).getByRole('menuitem', { name: 'User guide' }))
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenCalledWith('open_chat_link', {
      url: 'https://github.com/tommyri/sideband/blob/main/docs/user-guide.md',
    }),
  )
})
