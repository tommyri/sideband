// Formatting and validation for the Manage emoji page and Emoji limits (#78).
import type { EmojiLimitsView } from '../../emoji/api'

// The system's formats, as elsewhere in the app (DeviceList, AuditLog).
// 10 fraction digits show any number of bytes in KiB exactly.
const number = new Intl.NumberFormat(undefined, { maximumFractionDigits: 10 })
const parts = number.formatToParts(12345.5)
const group = parts.find((part) => part.type === 'group')?.value ?? ','
const decimal = parts.find((part) => part.type === 'decimal')?.value ?? '.'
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
// Exact: bytes / 1024 never needs more than 10 fraction digits, so a size that
// is not a whole number of KiB shows as, say, 97.65625 and reads back the same.
const kib = (bytes: number) => number.format(bytes / KIB)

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

/** A value of the field in its own unit, exactly: “128”, “1,000”, “97.65625”. */
const amount = (field: LimitField, value: number) => (field.scale === 1 ? count(value) : kib(value))

/** The value shown in the field before it is edited. */
export const fieldValue = (field: LimitField, limits: EmojiLimitsView) =>
  amount(field, limits[field.key])

/** “1 to 512 KiB” under Image size; “1 to 5,000” under the others. */
export const fieldRange = (field: LimitField, ceilings: EmojiLimitsView) =>
  `1 to ${amount(field, ceilings[field.key])}${field.key === 'imageBytes' ? ' KiB' : ''}`

/**
 * The value typed, in the unit sent (bytes for Image size), or null unless
 * it is a whole number there. Spaces and this locale's digit grouping are
 * ignored; a fraction of a KiB is accepted when it is a whole number of bytes.
 */
export function parseLimit(field: LimitField, text: string) {
  const plain = text.replace(/\s/g, '').replaceAll(group, '').replace(decimal, '.')
  if (!/^\d{1,9}(\.\d{1,10})?$/.test(plain)) return null
  const value = Number(plain) * field.scale
  return Number.isInteger(value) ? value : null
}

/** The field's error, or '' when the typed value is in range. */
export function fieldError(field: LimitField, text: string, ceilings: EmojiLimitsView) {
  const value = parseLimit(field, text)
  const maximum = ceilings[field.key]
  return value !== null && value >= field.scale && value <= maximum
    ? ''
    : `Enter a number from 1 to ${amount(field, maximum)}.`
}
