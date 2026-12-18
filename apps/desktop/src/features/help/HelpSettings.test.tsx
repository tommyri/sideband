import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { HelpSettings } from './HelpSettings'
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
  useSettings.setState({ route: { section: 'help' } })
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

function openHelp(running = false) {
  render(<HelpSettings guidedTests={{ running, open: testsOpened }} />)
  return screen.getByRole('group', { name: 'Help' })
}

it('lists help actions in keyboard order with guided tests last', () => {
  expect(
    within(openHelp())
      .getAllByRole('button')
      .map((item) => item.textContent?.trim()),
  ).toEqual([
    'Join a server',
    'Fix my microphone',
    'Link another computer',
    'User guide',
    'Report a problem',
    'Guided voice tests',
  ])
})

it('keeps the running state on the guided tests item', () => {
  const menu = openHelp(true)
  fireEvent.click(within(menu).getByRole('button', { name: 'Guided voice tests · running' }))
  expect(testsOpened).toHaveBeenCalledOnce()
})

it('opens a report without disturbing the active guided test', () => {
  const menu = openHelp(true)
  fireEvent.click(within(menu).getByRole('button', { name: 'Report a problem' }))
  expect(invokeBridge).toHaveBeenCalledWith('open_problem_report')
  expect(testsOpened).not.toHaveBeenCalled()
})

it('opens Add server for Join a server', () => {
  fireEvent.click(within(openHelp()).getByRole('button', { name: 'Join a server' }))
  expect(useAppStore.getState().connectOpen).toBe(true)
})

it('opens audio settings at the microphone for Fix my microphone', () => {
  fireEvent.click(within(openHelp()).getByRole('button', { name: 'Fix my microphone' }))
  expect(useSettings.getState().route).toEqual({ section: 'audio', audioFocus: 'microphone' })
})

it('links this computer when there is no profile yet', async () => {
  fireEvent.click(within(openHelp()).getByRole('button', { name: 'Link another computer' }))
  await waitFor(() =>
    expect(useSettings.getState().route).toEqual({ section: 'profile', profileSection: 'join' }),
  )
})

it('creates a link from this computer when it already has a profile', async () => {
  profile = 'Tommy'
  fireEvent.click(within(openHelp()).getByRole('button', { name: 'Link another computer' }))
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
  fireEvent.click(within(openHelp()).getByRole('button', { name: 'User guide' }))
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenCalledWith('open_chat_link', {
      url: 'https://github.com/tommyri/sideband/blob/8ffe90a1b2c3d4e5f60718293a4b5c6d7e8f9012/docs/user-guide.md',
    }),
  )
})

it('opens the current user guide for a clean local build', async () => {
  identity = { commit: '8ffe90a1b2c3d4e5f60718293a4b5c6d7e8f9012', dirty: false, origin: 'local' }
  fireEvent.click(within(openHelp()).getByRole('button', { name: 'User guide' }))
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenCalledWith('open_chat_link', {
      url: 'https://github.com/tommyri/sideband/blob/main/docs/user-guide.md',
    }),
  )
})
