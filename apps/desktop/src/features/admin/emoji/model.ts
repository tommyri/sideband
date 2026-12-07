// Formatting and validation for the Manage emoji page and Emoji limits (#78).
import type { EmojiLimitsView } from '../../emoji/api'

const number = new Intl.NumberFormat(undefined)
const day = new Intl.DateTimeFormat(undefined, { day: 'numeric', month: 'short' })
const dayWithYear = new Intl.DateTimeFormat(undefined, {
  day: 'numeric',
  month: 'short',
  year: 'numeric',
})
const spokenDay = new Intl.DateTimeFormat(undefined, { day: 'numeric', month: 'long' })
const spokenDayWithYear = new Intl.DateTimeFormat(undefined, {
  day: 'numeric',
  month: 'long',
  year: 'numeric',
})

export const count = (value: number) => number.format(value)

/** “2 Dec”, with the year when it is not this year. */
export function addedOn(at: number, spoken = false, now = new Date()) {
  const date = new Date(at)
  const thisYear = date.getFullYear() === now.getFullYear()
  return (
    spoken ? (thisYear ? spokenDay : spokenDayWithYear) : thisYear ? day : dayWithYear
  ).format(date)
}

const KIB = 1024
const kib = (bytes: number) =>
  number.format(bytes % KIB === 0 ? bytes / KIB : Math.round((bytes / KIB) * 10) / 10)

/** “128 KiB · 50 frames · 1,000 emoji · 30 adds per 10 min” */
export const limitsSummary = (limits: EmojiLimitsView) =>
  [
    `${kib(limits.imageBytes)} KiB`,
    `${count(limits.frames)} ${limits.frames === 1 ? 'frame' : 'frames'}`,
    `${count(limits.emoji)} emoji`,
    `${count(limits.addsPer10Minutes)} ${limits.addsPer10Minutes === 1 ? 'add' : 'adds'} per 10 min`,
  ].join(' · ')

export type LimitKey = keyof EmojiLimitsView

/** The fields in page order. Image size is edited in KiB and sent in bytes. */
export const limitFields = [
  { key: 'imageBytes', label: 'Image size', unit: 'KiB', scale: KIB },
  { key: 'frames', label: 'Animation frames', unit: 'frames', scale: 1 },
  { key: 'emoji', label: (server: string) => `Emoji on ${server}`, unit: 'emoji', scale: 1 },
  { key: 'addsPer10Minutes', label: 'Adds per member', unit: 'per 10 min', scale: 1 },
] as const satisfies readonly {
  key: LimitKey
  label: string | ((server: string) => string)
  unit: string
  scale: number
}[]

export type LimitField = (typeof limitFields)[number]

/** The largest value the field accepts, in its own unit. */
export const fieldMaximum = (field: LimitField, ceilings: EmojiLimitsView) =>
  Math.floor(ceilings[field.key] / field.scale)

/** The value shown in the field before it is edited. */
export const fieldValue = (field: LimitField, limits: EmojiLimitsView) =>
  field.scale === 1 ? count(limits[field.key]) : kib(limits[field.key])

/** “1 to 512 KiB” under Image size; “1 to 5,000” under the others. */
export const fieldRange = (field: LimitField, ceilings: EmojiLimitsView) =>
  `1 to ${count(fieldMaximum(field, ceilings))}${field.key === 'imageBytes' ? ' KiB' : ''}`

const group = number.formatToParts(10000).find((part) => part.type === 'group')?.value ?? ','

/** The whole number typed, ignoring spaces and this locale's digit grouping, or null. */
export function parseWhole(text: string) {
  const digits = text.replace(/\s/g, '').replaceAll(group, '')
  return /^\d{1,9}$/.test(digits) ? Number(digits) : null
}

/** The field's error, or '' when the typed value is in range. */
export function fieldError(field: LimitField, text: string, ceilings: EmojiLimitsView) {
  const value = parseWhole(text)
  const maximum = fieldMaximum(field, ceilings)
  return value !== null && value >= 1 && value <= maximum
    ? ''
    : `Enter a number from 1 to ${count(maximum)}.`
}
