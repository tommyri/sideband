import { act, cleanup, renderHook } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import {
  putBeside,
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
  useApps.setState({ apps: {}, posts: {}, beside: {} })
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
  setApps('night', [app('pip', ['card']), app('power', ['room'])], {
    a: 'pip',
    b: 'power',
    c: 'no',
  })
  const found = (server: string, message: string) =>
    renderHook(() => usePosted(server)).result.current(message)?.id
  expect(found('night', 'a')).toBe('pip')
  expect(['b', 'c', 'd'].map((message) => found('night', message))).toEqual([
    undefined,
    undefined,
    undefined,
  ])
  expect(found('day', 'a')).toBeUndefined()
})
