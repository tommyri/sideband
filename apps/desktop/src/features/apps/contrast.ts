// Keeps an app's words readable in any colour (#244).
export type Color = readonly [red: number, green: number, blue: number, solid: number]

/** WCAG AA for ordinary text. */
const READABLE = 4.5
const WHITE: Color = [255, 255, 255, 1]
const DARK: Color = [20, 24, 29, 1]
const BLACK: Color = [0, 0, 0, 1]
const PLATE = 0.86

export function readColor(hex: string): Color {
  const digits = hex.slice(1)
  const full = digits.length === 3 ? digits.replace(/./g, '$&$&') : digits
  const part = (at: number) => parseInt(full.slice(at, at + 2) || 'ff', 16)
  return [part(0), part(2), part(4), part(6) / 255]
}

/** `front` seen on top of `back`. */
export function over(front: Color, back: Color): Color {
  const mix = (a: number, b: number) => a * front[3] + b * (1 - front[3])
  return [mix(front[0], back[0]), mix(front[1], back[1]), mix(front[2], back[2]), 1]
}

function light([red, green, blue]: Color) {
  const part = (value: number) => {
    const c = value / 255
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * part(red) + 0.7152 * part(green) + 0.0722 * part(blue)
}

export function contrast(a: Color, b: Color) {
  const [x, y] = [light(a), light(b)]
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
}

export const css = ([r, g, b, a]: Color) =>
  `rgb(${Math.round(r)} ${Math.round(g)} ${Math.round(b)} / ${a})`

/** Every colour can be read on white or on black, and nearly all on dark. */
function plateFor(color: Color) {
  const best = contrast(color, DARK) >= contrast(color, WHITE) ? DARK : WHITE
  return contrast(color, best) >= READABLE ? best : BLACK
}

/**
 * How to draw words so that they can be read on everything behind them, or on a
 * solid plate if nobody knows what that is.
 */
export function readable(
  wanted: string,
  behind: readonly Color[] | null,
): { color: string; plate?: string } {
  if (!behind) {
    const color = wanted ? readColor(wanted) : WHITE
    return { color: css([color[0], color[1], color[2], 1]), plate: css(plateFor(color)) }
  }
  const worst = (color: Color, on: readonly Color[]) =>
    Math.min(...on.map((back) => contrast(over(color, back), back)))
  const withPlate = (color: Color) => {
    const base = plateFor(color)
    // Some of the picture shows through, unless that makes the words hard to read.
    const thin: Color = [base[0], base[1], base[2], PLATE]
    const clear =
      worst(
        color,
        behind.map((back) => over(thin, back)),
      ) >= READABLE
    const solid: Color = [color[0], color[1], color[2], 1]
    return { color: css(clear ? color : solid), plate: css(clear ? thin : base) }
  }
  if (!wanted) {
    const best = worst(WHITE, behind) >= worst(DARK, behind) ? WHITE : DARK
    return worst(best, behind) >= READABLE ? { color: css(best) } : withPlate(best)
  }
  const color = readColor(wanted)
  return worst(color, behind) >= READABLE ? { color: css(color) } : withPlate(color)
}
