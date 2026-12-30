import { useSyncExternalStore } from 'react'
import { useDisplay, type ClockFormat } from './preferences'

// Explicit clocks pair the English date conventions with the corresponding
// hour cycle. Match system leaves both choices to the webview.
export function timeFormats(mode: ClockFormat, timeZone?: string) {
  const locale = mode === 'system' ? undefined : mode === '24-hour' ? 'en-GB' : 'en-US'
  const hourCycle = mode === 'system' ? undefined : mode === '24-hour' ? 'h23' : 'h12'
  const format = (options: Intl.DateTimeFormatOptions) =>
    new Intl.DateTimeFormat(locale, { timeZone, hourCycle, ...options })
  const minutes = { hour: mode === '24-hour' ? '2-digit' : 'numeric', minute: '2-digit' } as const
  const seconds = { ...minutes, second: '2-digit' } as const
  const day = { day: 'numeric', month: 'short' } as const
  const shortDay = format(day)
  const dayWithYear = format({ ...day, year: 'numeric' })
  const spokenDay = format({ ...day, month: 'long' })
  const spokenDayWithYear = format({ ...day, month: 'long', year: 'numeric' })
  const eventDay = format({ ...day, year: 'numeric', weekday: 'short' })
  const weekday = format({ ...day, weekday: 'short' })
  const weekdayWithYear = format({ ...day, weekday: 'short', year: 'numeric' })
  const eventTime = format({ ...minutes, timeZoneName: 'short' })
  return {
    clock: format(minutes),
    clockSeconds: format(seconds),
    date: format({ year: 'numeric', month: 'numeric', day: 'numeric' }),
    mediumDate: format({ dateStyle: 'medium' }),
    dateTime: format({ year: 'numeric', month: 'numeric', day: 'numeric', ...seconds }),
    expiry: format({ dateStyle: 'medium', timeStyle: 'long' }),
    shortDay,
    /** A day so near that its year goes without saying. */
    nearDay: spokenDay,
    month: format({ month: 'short' }),
    addedOn(at: number, spoken = false) {
      const thisYear = new Date(at).getFullYear() === new Date().getFullYear()
      return (
        spoken ? (thisYear ? spokenDay : spokenDayWithYear) : thisYear ? shortDay : dayWithYear
      ).format(at)
    },
    /** The day of something planned. The year only when it is another one. */
    weekday: {
      format: (at: Date) =>
        (at.getFullYear() === new Date().getFullYear() ? weekday : weekdayWithYear).format(at),
    },
    eventLabel(ms: number) {
      return eventDay.format(ms) + ' · ' + eventTime.format(ms)
    },
    newYork: format({
      timeZone: 'America/New_York',
      weekday: 'long',
      day: 'numeric',
      month: 'long',
      ...minutes,
      timeZoneName: 'short',
    }),
  }
}

// Intl formatters capture their zone and locale at construction. Share one
// set across message rows and refresh it after a change in system settings.
function environment() {
  const { locale, timeZone, hourCycle } = new Intl.DateTimeFormat(undefined, {
    hour: 'numeric',
  }).resolvedOptions()
  return [locale, timeZone, hourCycle].join()
}
let system = environment()
let cached: ReturnType<typeof timeFormats> | undefined
let active: ClockFormat
function snapshot() {
  const mode = useDisplay.getState().clock
  if (!cached || active !== mode) {
    active = mode
    cached = timeFormats(mode)
  }
  return cached
}

const listeners = new Set<() => void>()
function refresh() {
  const next = environment()
  if (next === system) return
  system = next
  cached = undefined
  listeners.forEach((notify) => notify())
}

function subscribe(update: () => void) {
  if (!listeners.size) {
    window.addEventListener('focus', refresh)
    window.addEventListener('languagechange', refresh)
    refresh()
  }
  listeners.add(update)
  const unsubscribe = useDisplay.subscribe(update)
  return () => {
    unsubscribe()
    listeners.delete(update)
    if (!listeners.size) {
      window.removeEventListener('focus', refresh)
      window.removeEventListener('languagechange', refresh)
    }
  }
}

export function useTime() {
  return useSyncExternalStore(subscribe, snapshot)
}
