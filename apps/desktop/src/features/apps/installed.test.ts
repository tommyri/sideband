import { act, cleanup, renderHook } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import {
  putBeside,
  roundIn,
  setApps,
  useApps,
  useBeside,
  usePosted,
  type InstalledApp,
  type Place,
} from './installed'

const app = (id: string, places: Place[]): InstalledApp => ({
  id,
  name: id,
  places,
  code: '',
  data: {},
  save: async () => {},
})
const KEY = 'sideband.apps.beside'

afterEach(() => {
  cleanup()
  localStorage.clear()
  useApps.setState({ apps: {}, beside: {} })
})

it('keeps the app beside chat for each server and account, also after a restart', async () => {
  setApps('night', [app('pip', ['beside']), app('power', ['room'])])
  const beside = (server: string, user?: string) =>
    renderHook(() => useBeside(server, user)).result.current?.id
  act(() => putBeside('night', 'jules', 'pip'))
  expect(beside('night', 'jules')).toBe('pip')
  expect(beside('night', 'mina')).toBeUndefined()
  expect(beside('day', 'jules')).toBeUndefined()
  expect(beside('night')).toBeUndefined()
  // An app that can't show there, or is gone, doesn't.
  act(() => putBeside('night', 'mina', 'power'))
  expect(beside('night', 'mina')).toBeUndefined()
  act(() => setApps('night', []))
  expect(beside('night', 'jules')).toBeUndefined()

  vi.resetModules()
  const again = await import('./installed')
  expect(Object.values(again.useApps.getState().beside)).toEqual(['pip', 'power'])
  act(() => putBeside('night', 'jules', null))
  expect(Object.values(JSON.parse(localStorage.getItem(KEY)!))).toEqual(['power'])
})

it.each(['{', '[]', 'null', '{"a":1}'])(
  'starts with nothing beside chat after %s',
  async (saved) => {
    localStorage.setItem(KEY, saved)
    vi.resetModules()
    const { useApps } = await import('./installed')
    expect(useApps.getState().beside).toEqual({})
  },
)

it('finds the app of a message on its own server only', () => {
  setApps('night', [app('pip', ['card']), app('power', ['room'])])
  const found = (server: string, app?: string) =>
    renderHook(() => usePosted(server)).result.current(
      app === undefined ? {} : { appPost: { app, round: '2026-12-30' } },
    )?.id
  expect(found('night', 'pip')).toBe('pip')
  for (const other of ['power', 'gone', undefined]) expect(found('night', other)).toBeUndefined()
  expect(found('day', 'pip')).toBeUndefined()
})

it('shows the round of a card, open or not', () => {
  const earlier = { data: { round: { day: '2026-12-29' } }, save: async () => {} }
  const krillion = {
    ...app('krillion', ['card']),
    data: { round: { day: '2026-12-30' } },
    rounds: { '2026-12-29': earlier },
  }
  expect(roundIn(krillion, '2026-12-30')).toBe(krillion)
  expect(roundIn(krillion, '2026-12-29')).toBe(earlier)
  expect(roundIn(krillion, '2026-12-28')).toBeUndefined()
  const pip = app('pip', ['card'])
  expect(roundIn(pip, '2026-12-28')).toBe(pip)
})
