import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { StatsPage } from '../../lib/generated/StatsPage'
import type { StatsSummary } from '../../lib/generated/StatsSummary'
import { invokeBridge } from '../../lib/tauri'
import { useAppStore } from '../../store/app-store'
import { useSettings } from '../settings/navigation'
import { StatsScreen } from './StatsScreen'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => true }))
const hour = 60 * 60_000
const summary: StatsSummary = {
  current: false,
  towers: [{ friends: 2 * hour, alone: 0, messages: 0 }],
  friends: 2 * hour,
  alone: 0,
  days: 1,
  friendsBefore: null,
  people: [],
  week: Array.from({ length: 7 }, () => Array<number>(24).fill(0)),
  talked: 0,
  heard: 0,
  night: null,
  fullest: null,
  streak: null,
  speech: null,
  home: null,
  lastOut: 0,
  firstIn: 0,
  messages: 0,
  words: 0,
  replies: 0,
  files: 0,
  links: 0,
  gifs: 0,
  messageDays: 0,
  messagesBefore: null,
  emoji: [],
  loved: [],
  fan: null,
  cheered: null,
  replyBuddy: null,
  shared: 0,
  mostViewers: 0,
  watched: 0,
  watchedDays: 0,
  favourite: null,
}
let shown: Partial<StatsSummary>
let empty: Record<string, boolean>
beforeEach(() => {
  shown = {}
  empty = { alex: true, studio: false }
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    if (command === 'local_profiles')
      return { profiles: Object.keys(empty).map((id) => ({ id, name: id, photo: null })) }
    if (command === 'stats_settings') return { empty: empty[args?.profileId as string] }
    if (command !== 'stats_page') return
    const page: StatsPage = {
      recording: true,
      missed: false,
      months: ['2027-01', '2027-03'],
      period: (args?.period as string | null) ?? '2027-03',
      summary: { ...summary, ...shown },
      voiceFrom: '2027-01-03',
      textFrom: '2027-02-01',
    }
    return page
  })
  useAppStore.setState({ statsOpen: true, selectedServerId: null })
})
afterEach(() => {
  cleanup()
  vi.mocked(invokeBridge).mockReset()
})
async function open() {
  render(<StatsScreen />)
  await act(async () => {})
}
const asked = () =>
  vi
    .mocked(invokeBridge)
    .mock.calls.filter(([command]) => command === 'stats_page')
    .map(([, args]) => args)
const press = (key: string) =>
  act(async () => {
    fireEvent.keyDown(document.body, { key })
  })

it('leaves out every part without anything in it', async () => {
  await open()
  expect(screen.getAllByRole('heading').map((h) => h.textContent)).toEqual([
    'Your stats',
    'Time with friends',
  ])
  expect(screen.getByText('On 1 day')).toBeVisible()
  expect(screen.queryByText(/alone in a room/)).toBeNull()
  expect(screen.getByText(/messages from 1 February 2027/)).toBeVisible()
  expect(screen.queryByText(/NaN|undefined|null/)).toBeNull()
})

it('shows only profiles with stats, so no choice here', async () => {
  await open()
  expect(asked()).toEqual([{ profileId: 'studio', period: null }])
  expect(screen.queryByRole('button', { name: /^Profile/ })).toBeNull()
})

it('keeps the chosen profile when Settings closes, while it has stats', async () => {
  empty = { alex: false, studio: false }
  await open()
  expect(asked().at(-1)).toMatchObject({ profileId: 'alex' })
  await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Profile: alex' })))
  await act(async () => fireEvent.click(screen.getByRole('menuitem', { name: 'studio' })))
  const visit = async () => {
    await act(async () => useSettings.setState({ route: { section: 'privacy' } }))
    await act(async () => useSettings.setState({ route: null }))
  }
  await visit()
  expect(asked().at(-1)).toEqual({ profileId: 'studio', period: '2027-03' })
  empty = { alex: false, studio: true }
  await visit()
  expect(asked().at(-1)).toMatchObject({ profileId: 'alex' })
  expect(screen.queryByRole('button', { name: /^Profile/ })).toBeNull()
})

it('steps through months with the arrows and stops at the ends', async () => {
  await open()
  await press('ArrowRight')
  expect(asked()).toHaveLength(1)
  await press('ArrowLeft')
  expect(asked().at(-1)).toEqual({ profileId: 'studio', period: '2027-01' })
  await press('ArrowLeft')
  expect(asked()).toHaveLength(2)
  // A year goes back to the month it came from.
  await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Year' })))
  expect(asked().at(-1)).toMatchObject({ period: '2027' })
  await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Month' })))
  expect(asked().at(-1)).toMatchObject({ period: '2027-01' })
  await press('Escape')
  expect(useAppStore.getState().statsOpen).toBe(false)
})

it('does not blame a month that has just begun', async () => {
  shown = { friendsBefore: 9 * hour, current: true }
  await open()
  expect(screen.queryByText(/less than/)).toBeNull()
  cleanup()
  shown = { friendsBefore: 9 * hour }
  await open()
  expect(screen.getByText('7 h less than February')).toBeVisible()
})

it('never claims more replies with one member than there are', async () => {
  const member = { server: 'one', id: 'jules', name: 'Jules' }
  shown = { messages: 9, replies: 3, replyBuddy: { member, amount: 12 } }
  await open()
  expect(screen.getByText('12 replies between you')).toBeVisible()
  expect(screen.queryByText('12 with Jules')).toBeNull()
})
