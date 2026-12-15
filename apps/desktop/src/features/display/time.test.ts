import { act, cleanup, renderHook } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { useDisplay } from './preferences'
import { timeFormats, useTime } from './time'
import { eventInstant, wallTime } from '../welcome/time'
import { dayLabel } from '../chat/model'

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
  useDisplay.setState({ clock: '24-hour' })
})

it('pairs each clock with its date order, including midnight and noon', () => {
  const midnight = Date.UTC(2026, 11, 18)
  const noon = Date.UTC(2026, 11, 18, 12)
  const evening = Date.UTC(2026, 11, 18, 18, 7, 4)
  const twelve = timeFormats('12-hour', 'UTC')
  const twentyFour = timeFormats('24-hour', 'UTC')
  expect(twelve.clock.format(midnight)).toBe('12:00 AM')
  expect(twelve.clock.format(noon)).toBe('12:00 PM')
  expect(twelve.clock.format(evening)).toBe('6:07 PM')
  expect(twelve.clockSeconds.format(evening)).toBe('6:07:04 PM')
  expect(twelve.dateTime.format(evening)).toBe('12/18/2026, 6:07:04 PM')
  expect(twelve.shortDay.format(evening)).toBe('Dec 18')
  expect(twentyFour.clock.format(midnight)).toBe('00:00')
  expect(twentyFour.clock.format(noon)).toBe('12:00')
  expect(twentyFour.clock.format(evening)).toBe('18:07')
  expect(twentyFour.clockSeconds.format(evening)).toBe('18:07:04')
  expect(twentyFour.dateTime.format(evening)).toBe('18/12/2026, 18:07:04')
  expect(twentyFour.shortDay.format(evening)).toBe('18 Dec')
})

it('keeps one event instant when the member crosses a day boundary', () => {
  const instant = eventInstant('2026-12-18', '00:30', 'Europe/Oslo')!
  const oslo = timeFormats('24-hour', 'Europe/Oslo')
  const newYork = timeFormats('12-hour', 'America/New_York')
  expect(oslo.eventLabel(instant)).toMatch(/^Fri, 18 Dec 2026 · 00:30 /)
  expect(newYork.eventLabel(instant)).toMatch(/^Thu, Dec 17, 2026 · 6:30 PM /)
  expect(wallTime(instant, 'Europe/Oslo')).toEqual({ date: '2026-12-18', time: '00:30' })
})

it('updates every open surface together and restores system formatting', () => {
  const a = renderHook(useTime)
  const b = renderHook(useTime)
  const at = new Date(2001, 11, 18, 18, 7).getTime()
  expect(a.result.current.clock.format(at)).toBe('18:07')
  expect(dayLabel(at, a.result.current.date)).toBe('18/12/2001')
  act(() => useDisplay.setState({ clock: '12-hour' }))
  expect(a.result.current.clock.format(at)).toBe('6:07 PM')
  expect(dayLabel(at, b.result.current.date)).toBe('12/18/2001')
  a.unmount()
  act(() => useDisplay.setState({ clock: 'system' }))
  expect(b.result.current.clock.format(at)).toBe(
    new Date(at).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' }),
  )
  expect(b.result.current.date.format(at)).toBe(new Date(at).toLocaleDateString())
})

it('checks the system environment once on focus and releases the listener after unmount', () => {
  const a = renderHook(useTime)
  const b = renderHook(useTime)
  const check = vi.spyOn(Intl.DateTimeFormat.prototype, 'resolvedOptions')
  act(() => window.dispatchEvent(new Event('focus')))
  expect(check).toHaveBeenCalledOnce()
  a.unmount()
  b.unmount()
  act(() => window.dispatchEvent(new Event('focus')))
  expect(check).toHaveBeenCalledOnce()
})
