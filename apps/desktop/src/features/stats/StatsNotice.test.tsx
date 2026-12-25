import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import { invokeBridge } from '../../lib/tauri'
import { useAppStore } from '../../store/app-store'
import { closeSettings, openSettings, useSettings } from '../settings/navigation'
import { StatsNotice } from './StatsNotice'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => true }))
let appear: () => void
let waiting: Set<string>
beforeEach(() => {
  waiting = new Set(['alex', 'studio'])
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(callback: (entries: { isIntersecting: boolean }[]) => void) {
        appear = () => callback([{ isIntersecting: true }])
      }
      observe() {}
      disconnect() {}
    },
  )
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    const id = args?.profileId as string
    if (command === 'stats_settings')
      return { recording: true, notice: waiting.has(id), empty: true }
    if (command === 'stats_notice' && args?.answered) waiting.delete(id)
    if (command === 'local_profiles')
      return {
        profiles: [
          { id: 'alex', name: 'Alex' },
          { id: 'studio', name: 'Studio' },
        ],
      }
  })
})
afterEach(() => {
  cleanup()
  closeSettings()
  vi.unstubAllGlobals()
  vi.mocked(invokeBridge).mockReset()
})

const server = (id: string, connectedProfileId?: string, kind = 'connected') =>
  ({ id, connectedProfileId, status: { kind } }) as ServerSummary
async function start(...servers: ServerSummary[]) {
  useAppStore.setState({ servers })
  render(<StatsNotice />)
  await act(async () => {})
}
const bar = () => screen.queryByRole('region', { name: 'Your stats' })
const told = () =>
  vi
    .mocked(invokeBridge)
    .mock.calls.filter(([command]) => command === 'stats_notice')
    .map(([, args]) => [args?.profileId, args?.answered])

it('waits until a profile has joined a server', async () => {
  await start(server('one', 'alex', 'connecting'), server('two'))
  expect(bar()).toBeNull()
  act(() => useAppStore.setState({ servers: [server('one', 'alex')] }))
  await act(async () => {})
  expect(bar()).toHaveTextContent('Sideband now records stats for Alex.')
})

it('starts recording only once it is on screen', async () => {
  await start(server('one', 'alex'))
  expect(told()).toEqual([])
  appear()
  expect(told()).toEqual([['alex', false]])
})

it('asks for each profile once, and never again after Dismiss', async () => {
  await start(server('one', 'alex'), server('two', 'studio'), server('three', 'alex'))
  await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Dismiss' })))
  expect(bar()).toHaveTextContent('Sideband now records stats for Studio.')
  await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Dismiss' })))
  expect(bar()).toBeNull()
  expect(told()).toEqual([
    ['alex', true],
    ['studio', true],
  ])
})

it('ends when Privacy opens, from here or from Settings', async () => {
  await start(server('one', 'alex'))
  await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Open Privacy' })))
  expect(useSettings.getState().route).toEqual({ section: 'privacy', focusStats: true })
  expect(told()).toEqual([['alex', true]])
  act(() => closeSettings())
  expect(bar()).toBeNull()
})

it('stays while other settings are open', async () => {
  await start(server('one', 'alex'))
  act(() => openSettings('help'))
  expect(bar()).not.toBeNull()
  expect(told()).toEqual([])
})
