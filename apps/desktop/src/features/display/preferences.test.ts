import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { invokeBridge } from '../../lib/tauri'
import { installDisplay, readDisplay, useDisplay } from './preferences'

vi.mock('../../lib/tauri', () => ({
  isTauri: () => true,
  invokeBridge: vi.fn(async () => {}),
}))

const defaults = {
  theme: 'dark',
  size: 100,
  clock: '24-hour',
  spacing: 'comfortable',
  autoMedia: true,
  autoplayGifs: true,
  linkPreviews: true,
}
const key = 'sideband.display.v1'
let stop: (() => void) | undefined
let media: EventTarget & { matches: boolean }
beforeEach(() => {
  media = Object.assign(new EventTarget(), { matches: true })
  vi.stubGlobal('matchMedia', () => media)
  useDisplay.setState(readDisplay())
})
afterEach(() => {
  stop?.()
  stop = undefined
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  vi.clearAllMocks()
  localStorage.removeItem(key)
  delete document.documentElement.dataset.theme
  delete document.documentElement.dataset.spacing
})

it('starts dark and keeps valid choices when the storage value is damaged', () => {
  for (const value of ['broken', 'null', '42', '{"theme":false,"size":0,"spacing":[],"clock":1}']) {
    localStorage.setItem(key, value)
    expect(readDisplay()).toEqual(defaults)
  }
  localStorage.setItem(key, '{"theme":"light","size":"125","spacing":"compact"}')
  expect(readDisplay()).toEqual({ ...defaults, theme: 'light', spacing: 'compact' })
})

it('applies the saved appearance before revealing the window, including after restart', () => {
  stop = installDisplay()
  expect(invokeBridge).toHaveBeenCalledWith('apply_display', {
    theme: 'dark',
    size: 100,
    reveal: true,
  })
  const changed = {
    theme: 'light',
    size: 125,
    spacing: 'compact',
    clock: '12-hour',
    autoMedia: false,
    autoplayGifs: false,
    linkPreviews: false,
  } as const
  useDisplay.setState(changed)
  expect(invokeBridge).toHaveBeenLastCalledWith('apply_display', {
    theme: 'light',
    size: 125,
    reveal: false,
  })
  expect(document.documentElement.dataset.spacing).toBe('compact')
  stop()
  expect(readDisplay()).toEqual(changed)
  useDisplay.setState(readDisplay())
  stop = installDisplay()
  expect(invokeBridge).toHaveBeenLastCalledWith('apply_display', {
    theme: 'light',
    size: 125,
    reveal: true,
  })
  useDisplay.setState({ clock: 'system' })
  expect(invokeBridge).toHaveBeenCalledTimes(3)
})

it('tracks OS changes only in system mode and clears the native override', () => {
  stop = installDisplay()
  const theme = () => document.documentElement.dataset.theme
  useDisplay.setState({ theme: 'system' })
  expect(invokeBridge).toHaveBeenLastCalledWith('apply_display', {
    theme: null,
    size: 100,
    reveal: false,
  })
  expect(theme()).toBe('dark')
  media.matches = false
  media.dispatchEvent(new Event('change'))
  expect(theme()).toBe('light')
  useDisplay.setState({ theme: 'light' })
  media.matches = true
  media.dispatchEvent(new Event('change'))
  expect(theme()).toBe('light')
  expect(readDisplay().theme).toBe('light')
})
it('applies changes from another window without persisting them again', () => {
  stop = installDisplay()
  localStorage.setItem(key, JSON.stringify({ ...defaults, theme: 'light', autoMedia: false }))
  const write = vi.spyOn(Storage.prototype, 'setItem')
  window.dispatchEvent(new StorageEvent('storage', { key }))
  expect(useDisplay.getState().autoMedia).toBe(false)
  expect(document.documentElement.dataset.theme).toBe('light')
  expect(write).not.toHaveBeenCalled()
})

it('keeps the interface usable without writable storage', () => {
  vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
    throw new Error('full')
  })
  stop = installDisplay()
  useDisplay.setState({ theme: 'light' })
  expect(document.documentElement.dataset.theme).toBe('light')
})
