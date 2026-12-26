import { mix } from '../review/sky'
import type { Stage } from '../review/geometry'
import { circle, outline } from './train'
import { order, type Scene } from './story'

/** The sky from top to bottom, then the far mountains, the hills and the snow
 * on them. The same in both themes, like the server covers. */
type Season = readonly [
  top: string,
  middle: string,
  low: string,
  far: string,
  hill: string,
  snow: string | null,
]
export const seasons: Record<Scene, Season> = {
  cover: ['#1b2350', '#44457c', '#cf8fa3', '#4b5089', '#8794c6', '#dfe6f7'],
  time: ['#17234c', '#35508a', '#8fb2d0', '#4a6399', '#a3b7da', '#eef3fb'],
  people: ['#1f2855', '#5b4a80', '#e3a0a8', '#5a5288', '#4c7a72', '#e8c6d4'],
  days: ['#090e24', '#101838', '#2a3363', '#161d42', '#0f2a37', null],
  night: ['#0b1230', '#1a2856', '#465a92', '#22305f', '#143243', null],
  rooms: ['#10283f', '#1d5264', '#8cc6ae', '#28596a', '#2c6e5c', null],
  talk: ['#2a2350', '#7f466b', '#f0a068', '#6b3f68', '#56524f', null],
  chat: ['#291e44', '#713b55', '#dc8857', '#5f3553', '#8a4b3c', null],
  emoji: ['#221a40', '#55325d', '#bb6a64', '#45294f', '#6d3f43', null],
  shares: ['#0f152d', '#232a4d', '#484b71', '#1f2546', '#2b2f49', null],
  you: ['#131a3d', '#303566', '#7a6b9d', '#353b6d', '#6f7cae', '#d5dcf1'],
  end: ['#0a0f2c', '#1d2254', '#5c4180', '#262a5c', '#5a669b', '#cdd5ee'],
}
export const treesOf = (hill: string) => mix(hill, '#0c1a2a', 0.52)
export const crownsOf = (scene: Scene) =>
  scene === 'chat' || scene === 'emoji'
    ? ['#c9703a', '#a94a38', '#d99a45']
    : Array(3).fill(mix('#7d8a4a', treesOf(seasons[scene][4]), 0.5))

const FAR = { heights: [90, 190, 110, 230, 130, 170, 80, 250, 140], step: 128, shift: 40, low: 40 }
const HILL = { heights: [40, 62, 70, 52, 30, 44, 78, 84, 60], step: 90, shift: 10, low: 14 }
/** Every scene is this many corners further. */
const ON = 3
const kOf = (stage: Stage) => (stage.compact ? 0.62 : 1)

/** How far the mountains and the hills have gone by. */
export function passed(stage: Stage, scene: Scene) {
  const far = -order.indexOf(scene) * ON * kOf(stage)
  return { far: far * FAR.step, hills: far * HILL.step }
}

/** The corners of a ridge that is long enough for the whole ride. */
function ridge(stage: Stage, { heights, step, shift, low }: typeof FAR) {
  const k = kOf(stage)
  const wide = stage.width + ((order.length - 1) * ON + 2) * step * k
  return Array.from({ length: Math.ceil(wide / (step * k)) }, (_, i) => {
    const x = -20 - shift * k + i * step * k
    return [x, stage.base - (low + heights[i % heights.length]!) * k] as const
  })
}
function filled(points: (readonly [number, number])[], base: number) {
  return outline([[points[0]![0], base], ...points, [points.at(-1)![0], base]])
}

type Point = readonly [number, number]
function cap(before: Point, top: Point, after: Point, k: number) {
  const down = (to: Point, part: number) =>
    [top[0] + (to[0] - top[0]) * part, top[1] + (to[1] - top[1]) * part] as const
  const [left, right] = [down(before, 0.3), down(after, 0.3)]
  return outline([
    top,
    right,
    [top[0] + (right[0] - top[0]) * 0.3, right[1] - 6 * k],
    [top[0], Math.max(left[1], right[1])],
    [top[0] + (left[0] - top[0]) * 0.4, left[1] - 8 * k],
    left,
  ])
}

/** The land of the whole ride. It is moved, and the season paints it. */
export function landscape(stage: Stage) {
  const { width, base } = stage
  const k = kOf(stage)
  const peaks = ridge(stage, FAR)
  const hills = ridge(stage, HILL)
  const snow = peaks
    .map((top, i) => {
      const [before, after] = [peaks[i - 1], peaks[i + 1]]
      if (!before || !after || top[1] >= Math.min(before[1], after[1])) return ''
      return cap(before, top, after, k)
    })
    .join('')
  let [firs, trunks] = ['', '']
  const crowns = ['', '', '']
  for (let from = 0; from < hills.at(-1)![0]; from += width)
    for (let i = 0; i < 26; i++) {
      const x = from + ((i * 149 + 23) % width)
      const tall = (34 + ((i * 13) % 26)) * k
      const y = base - (4 + ((i * 7) % 18)) * k
      firs += outline([
        [x, y - tall],
        [x + tall * 0.26, y],
        [x - tall * 0.26, y],
      ])
      trunks += `M${x - 1.5 * k} ${y - tall * 0.5}h${3 * k}v${tall * 0.5}h${-3 * k}z`
      crowns[i % 3] += circle(x, y - tall * 0.68, tall * 0.31)
    }
  return { mountains: filled(peaks, base), hills: filled(hills, base), snow, firs, trunks, crowns }
}

/** The text has a clear sky. */
const clear = ({ compact }: Stage, x: number, y: number) =>
  x >= (compact ? 430 : 600) || y >= (compact ? 230 : 380)

/** What falls: snow, blossom or leaves. */
export function falling(stage: Stage, count: number) {
  return Array.from({ length: count }, (_, index) => ({
    index,
    x: (index * 211 + 37) % stage.width,
    y: ((index * 127 + 71) % Math.floor(stage.base - 60)) + 50,
  })).filter(({ x, y }) => clear(stage, x, y))
}
export function stars(stage: Stage) {
  return Array.from({ length: 40 }, (_, index) => ({
    index,
    x: ((index * 197 + 61) % (stage.width - 40)) + 20,
    y: ((index * 83 + 17) % Math.floor(stage.base * 0.55)) + 60,
  })).filter(({ x, y }) => clear(stage, x, y))
}
