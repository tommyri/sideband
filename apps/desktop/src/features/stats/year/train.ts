import { LIT } from '../review/sky'

/** One filled outline. The windows of row `light` light up in turn. */
export type Shape = { d: string; fill: string; opacity?: number; light?: number }

export const TRAIN = '#df5f52'
export const ROOF = '#39233f'
export const STRIPE = '#ffe6c7'
const WHEEL = '#11142a'
const HUB = '#6b6f8f'

export function rect(x: number, y: number, w: number, h: number, r = 0) {
  if (!r) return `M${x} ${y}h${w}v${h}h${-w}z`
  const c = Math.min(r, w / 2, h / 2)
  const turn = (dx: number, dy: number) => `a${c} ${c} 0 0 1 ${dx} ${dy}`
  return (
    `M${x + c} ${y}h${w - 2 * c}${turn(c, c)}v${h - 2 * c}${turn(-c, c)}` +
    `h${2 * c - w}${turn(-c, -c)}v${2 * c - h}${turn(c, -c)}z`
  )
}
export const circle = (x: number, y: number, r: number) =>
  `M${x - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0z`
export const outline = (points: readonly (readonly [number, number])[]) =>
  `M${points.map((point) => point.join(' ')).join('L')}z`

/** Wheels of size `d` that stand on `base`. */
export function wheels(xs: number[], base: number, d: number): Shape[] {
  const all = (r: number) => xs.map((x) => circle(x, base - d / 2, r)).join('')
  return [
    { d: all(d / 2), fill: WHEEL },
    { d: all(d * 0.18), fill: HUB },
  ]
}

type Carriage = {
  columns?: number
  rows?: number
  lit?: number
  wheel?: number
  /** With four, they stand in pairs. */
  axles?: 2 | 4
}

/** Where a carriage of height `h` begins, above its wheels. */
export const topOf = (base: number, h: number, wheel = Math.max(8, h * 0.2)) =>
  base - h - wheel * 0.55

/** A carriage on the rails. The lit windows count from the bottom left. */
export function carriage(
  x: number,
  base: number,
  w: number,
  h: number,
  {
    columns = 0,
    rows = 1,
    lit = 0,
    wheel = Math.max(8, h * 0.2),
    axles = w < 160 ? 2 : 4,
  }: Carriage = {},
): Shape[] {
  const top = topOf(base, h, wheel)
  const at =
    axles === 2
      ? [w * 0.18, w * 0.82]
      : [w * 0.08, w * 0.08 + wheel * 1.2, w * 0.92 - wheel * 1.2, w * 0.92]
  const shapes: Shape[] = [
    ...wheels(
      at.map((left) => x + left),
      base,
      wheel,
    ),
    { d: rect(x, top + h * 0.06, w, h * 0.94, Math.min(8, h * 0.1)), fill: TRAIN },
    { d: rect(x + w * 0.02, top, w * 0.96, h * 0.12, h * 0.06), fill: ROOF },
    { d: rect(x, top + h * 0.86, w, Math.max(2, h * 0.035)), fill: STRIPE },
  ]
  if (!columns) return shapes
  const gap = (w * 0.24) / (columns + 1)
  const wide = (w * 0.76) / columns
  const space = (h * 0.64) / rows
  const pane = (k: number) =>
    rect(
      x + gap + (k % columns) * (wide + gap),
      top + h * 0.82 - (Math.floor(k / columns) + 1) * space + space * 0.1,
      wide,
      space * 0.76,
      Math.min(3, wide * 0.2),
    )
  const all = Array.from({ length: columns * rows }, (_, k) => k)
  shapes.push({ d: all.map(pane).join(''), fill: ROOF })
  for (let row = 0; row * columns < lit; row++)
    shapes.push({
      d: all
        .slice(row * columns, Math.min(lit, (row + 1) * columns))
        .map(pane)
        .join(''),
      fill: LIT,
      light: row,
    })
  return shapes
}

/** The front of the train. It goes to the right. */
export function engine(x: number, base: number, h: number): Shape[] {
  const [w, d] = [h * 1.9, Math.max(8, h * 0.24)]
  const top = base - h - d * 0.55
  const corners = (points: [number, number][]) =>
    outline(points.map(([right, down]) => [x + w * right, top + h * down] as const))
  return [
    ...wheels([x + w * 0.18, x + w * 0.4, x + w * 0.74], base, d),
    {
      d: corners([
        [0, 0.06],
        [0.66, 0.06],
        [0.86, 0.42],
        [1, 0.62],
        [1, 1],
        [0, 1],
      ]),
      fill: TRAIN,
    },
    { d: rect(x, top, w * 0.68, h * 0.12, h * 0.06), fill: ROOF },
    {
      d:
        corners([
          [0.5, 0.2],
          [0.66, 0.2],
          [0.79, 0.46],
          [0.5, 0.46],
        ]) + rect(x + w * 0.1, top + h * 0.2, w * 0.3, h * 0.27, 2),
      fill: LIT,
    },
    { d: rect(x, top + h * 0.8, w, Math.max(2, h * 0.05)), fill: STRIPE },
    { d: circle(x + w * 0.95, top + h * 0.7, h * 0.06), fill: '#fff6dc' },
  ]
}

/** An engine that begins at `front`, with lit carriages behind it. */
export function train(
  front: number,
  base: number,
  h: number,
  {
    count,
    wide,
    gap,
    windows,
    axles,
  }: { count: number; wide: number; gap: number; windows: number; axles?: 2 | 4 },
): Shape[] {
  return [
    ...engine(front, base, h),
    ...Array.from({ length: count }, (_, i) =>
      carriage(front - (i + 1) * (wide + gap), base, wide, h, {
        columns: windows,
        lit: windows,
        axles,
      }),
    ).flat(),
  ].map((shape) => ({ ...shape, light: undefined }))
}
