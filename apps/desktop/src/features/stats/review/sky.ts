import type { CSSProperties } from 'react'
import { order, type Scene } from './story'

export { order, type Scene }

// The night has the same colors in both themes, like the server covers.
export const TOWER = '#0f1428'
export const LIT = '#ffd58a'

export type Colors = readonly [top: string, middle: string, low: string]
/** From dusk, through the darkest scenes in the middle, to sunrise. */
export const skies: Record<Scene, Colors> = {
  cover: ['#2b2553', '#7d4471', '#ef9270'],
  time: ['#1e1f49', '#50305f', '#b15c70'],
  people: ['#171a3c', '#3b2b57', '#7f4868'],
  week: ['#121632', '#2a2650', '#573d69'],
  night: ['#0b1028', '#171c40', '#2e2f60'],
  room: ['#0a0f26', '#161b3e', '#33305f'],
  chat: ['#0c122c', '#1b2450', '#3a3f74'],
  emoji: ['#0f1533', '#232a5a', '#4c4780'],
  shares: ['#141b3f', '#343264', '#6a4f86'],
  you: ['#1b244e', '#4b3f74', '#a0648a'],
  end: ['#27376f', '#8a5c8c', '#f5a987'],
}

/** `part` of color a over color b, so that nothing shines through. */
export function mix(a: string, b: string, part: number) {
  const channel = (color: string, at: number) => parseInt(color.slice(at, at + 2), 16)
  const mixed = [1, 3, 5].map((at) =>
    Math.round(channel(a, at) * part + channel(b, at) * (1 - part))
      .toString(16)
      .padStart(2, '0'),
  )
  return '#' + mixed.join('')
}

export function skyStyle([top, middle, low]: Colors, end: number) {
  return {
    '--sky-top': top,
    '--sky-middle': middle,
    '--sky-low': low,
    '--sky-end': `${end * 100}%`,
    '--walls': mix(TOWER, mix(middle, low, 0.5), 0.6),
  } as CSSProperties
}
