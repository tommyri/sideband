import type { Sound } from '../model'

/** Longest sound of an event, in seconds. */
export const LONGEST = 5
export const SHORTEST = 0.1
/** Heights of the waveform in each second. */
export const PEAKS = 100
/** A longer file shows a close-up beside the whole of it, both in seconds. */
export const LONG_FILE = 60
export const CLOSE_UP = 20

export type Draft = {
  name: string
  author: string
  /** Something was changed, and is saved as a draft. */
  started: boolean
  sounds: Partial<Record<Sound, { file: string; length: number }>>
}
export type Part = { start: number; end: number }

// In this order, because "unmute" is no "mute" and "reconnected" no "connected".
const words: [Sound, RegExp][] = [
  ['banned', /\b(ban|banned)\b/],
  ['kicked', /\b(kick|kicked)\b/],
  ['moved', /\b(move|moved)\b/],
  ['deafen', /\b(deaf|deafen|deafened)\b/],
  ['unmute', /\b(unmute|unmuted|undeafen|undeafened)\b/],
  ['mute', /\b(mute|muted)\b/],
  ['directMessage', /\b(direct ?messages?|dms?|private ?messages?|whisper)\b/],
  ['mention', /\b(mention|mentions|mentioned|ping)\b/],
  ['channelMessage', /\b(channel ?messages?|messages?|chat)\b/],
  ['lost', /\b(lost|disconnect|disconnected)\b/],
  ['restored', /\b(restored|reconnect|reconnected|connected)\b/],
  ['join', /\b(join|joined|enter|entered)\b/],
  ['leave', /\b(leave|left|exit)\b/],
]

/** The event that a file is named after. */
export function matchSound(file: string): Sound | undefined {
  const name = file
    .replace(/\.[^.]*$/, '')
    .replace(/([a-z])([A-Z])/g, '$1 $2')
    .toLowerCase()
    .replace(/[^a-z]+/g, ' ')
  return words.find(([, pattern]) => pattern.test(name))?.[0]
}

/** A place in a file, with hours or minutes when `within` has them. */
export function formatTime(seconds: number, within = seconds) {
  const tenths = Math.round(seconds * 10)
  const s = (tenths % 600) / 10
  const minutes = Math.floor(tenths / 600)
  if (within < 60) return (tenths / 10).toFixed(1)
  const rest = s.toFixed(1).padStart(4, '0')
  if (within < 3600) return `${minutes}:${rest}`
  return `${Math.floor(minutes / 60)}:${String(minutes % 60).padStart(2, '0')}:${rest}`
}

export function parseTime(text: string): number | undefined {
  const parts = text.trim().replace(',', '.').split(':')
  if (parts.length > 3 || parts.some((part) => !/^\d+(\.\d*)?$/.test(part))) return undefined
  return parts.reduce((total, part) => total * 60 + Number(part), 0)
}

/** How long something is, for reading. */
export function lengthOf(seconds: number) {
  if (seconds < 60) return `${seconds.toFixed(1)} s`
  const minutes = Math.round(seconds / 60)
  if (minutes < 60) return `${minutes} min`
  const rest = minutes % 60
  return `${Math.floor(minutes / 60)} h${rest ? ` ${rest} min` : ''}`
}

/** The heights that are read so far. It grows without a new array each time. */
export class Waveform {
  private heights = new Uint8Array(6000)
  count = 0
  highest = 0

  add(more: ArrayLike<number>) {
    if (this.count + more.length > this.heights.length) {
      const larger = new Uint8Array(Math.max(this.heights.length * 2, this.count + more.length))
      larger.set(this.heights)
      this.heights = larger
    }
    this.heights.set(more, this.count)
    for (let i = 0; i < more.length; i++) this.highest = Math.max(this.highest, more[i]!)
    this.count += more.length
  }

  /** The highest between two times in seconds, from 0 to 1. Undefined where nothing is read. */
  between(from: number, to: number): number | undefined {
    const first = Math.max(0, Math.floor(from * PEAKS))
    if (first >= this.count) return undefined
    const last = Math.min(this.count, Math.max(first + 1, Math.ceil(to * PEAKS)))
    let height = 0
    for (let i = first; i < last; i++) height = Math.max(height, this.heights[i]!)
    return this.highest ? height / this.highest : 0
  }

  /** Where it stops being silent, in seconds. */
  firstSound(): number | undefined {
    // A quiet start of what follows counts, noise in a recording doesn't.
    const loud = Math.max(3, this.highest * 0.05)
    for (let i = 0; i < this.count; i++) if (this.heights[i]! >= loud) return i / PEAKS
    return undefined
  }
}

/** The part to begin with: from the first sound, for as long as it can be. */
export function firstPart(wave: Waveform, length: number): Part {
  const start = Math.min(wave.firstSound() ?? 0, Math.max(0, length - SHORTEST))
  return { start, end: Math.min(length, start + LONGEST) }
}

/** Moves one end, or both, and keeps the part within the file and its limits. */
export function movePart(
  part: Part,
  edge: 'start' | 'end' | 'both',
  to: number,
  length: number,
): Part {
  const within = (value: number, low: number, high: number) =>
    Math.min(Math.max(value, low), Math.max(low, high))
  if (edge === 'both') {
    const size = part.end - part.start
    const start = within(to, 0, length - size)
    return { start, end: start + size }
  }
  if (edge === 'start')
    return { ...part, start: within(to, Math.max(0, part.end - LONGEST), part.end - SHORTEST) }
  return {
    ...part,
    end: within(to, part.start + SHORTEST, Math.min(length, part.start + LONGEST)),
  }
}

/** A typed time. The other end follows when it would be too near or too far. */
export function typePart(part: Part, edge: 'start' | 'end', to: number, length: number): Part {
  if (edge === 'start') {
    const start = Math.min(Math.max(0, to), Math.max(0, length - SHORTEST))
    const fits = part.end - start >= SHORTEST && part.end - start <= LONGEST
    const size = part.end - part.start
    return { start, end: fits ? part.end : Math.min(length, start + size) }
  }
  const end = Math.min(Math.max(SHORTEST, to), length)
  const fits = end - part.start >= SHORTEST && end - part.start <= LONGEST
  return { start: fits ? part.start : Math.max(0, end - (part.end - part.start)), end }
}
