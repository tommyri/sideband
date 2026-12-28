// Where people stand, and whose names show (#244). Everything is in pixels on
// the screen. The author says where someone goes; this only makes room.

export interface Rect {
  left: number
  top: number
  right: number
  bottom: number
}
export interface Spot {
  x: number
  y: number
  /** Half the width of the picture. */
  r: number
}
export interface Name {
  w: number
  h: number
  /** You and anyone talking. Their names always show. */
  keep: boolean
}

/** The ring around a picture, and the air between two. */
const RING = 3
const AIR = 4
/** From the edge of a picture to its name. */
export const NAME_BELOW = 8
const EDGE = 2

export const touches = (a: Rect, b: Rect) =>
  a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom

const between = (least: number, value: number, most: number) =>
  Math.max(least, Math.min(value, Math.max(least, most)))

/**
 * Moves people apart so that nobody is hidden, and off anything that can be
 * pressed. Someone who already has room stays exactly where the author said.
 */
export function makeRoom(
  people: readonly Spot[],
  pressable: readonly Rect[],
  width: number,
  height: number,
  nameHeight: number,
): Spot[] {
  const spots = people.map((spot) => ({ ...spot }))
  // Only those the author put inside the frame are kept there.
  const inside = people.map(({ x, y }) => x >= 0 && y >= 0 && x <= width && y <= height)
  const far = (r: number) => 2 * r * Math.max(1.2, 0.8 * Math.sqrt(people.length))
  for (let round = 0; round < 60; round++) {
    let moved = false
    const push = (spot: Spot, x: number, y: number) => {
      spot.x += x
      spot.y += y
      moved = true
    }
    spots.forEach((a, i) => {
      for (let j = i + 1; j < spots.length; j++) {
        const b = spots[j]!
        const [dx, dy] = [b.x - a.x, b.y - a.y]
        const apart = Math.hypot(dx, dy)
        const short = a.r + b.r + 2 * RING + AIR - apart
        if (short <= 0.5) continue
        // Two in the same place go in a direction of their own, always the same.
        const [ux, uy] =
          apart > 0.01 ? [dx / apart, dy / apart] : [Math.cos(i + j), Math.sin(i + j)]
        push(a, (-ux * short) / 2, (-uy * short) / 2)
        push(b, (ux * short) / 2, (uy * short) / 2)
      }
    })
    spots.forEach((spot, i) => {
      const reach = spot.r + RING
      for (const thing of pressable) {
        // Something this large is a place to stand on.
        if (Math.min(thing.right - thing.left, thing.bottom - thing.top) > 6 * spot.r) continue
        const ways = [
          thing.left - reach - spot.x,
          thing.right + reach - spot.x,
          thing.top - reach - spot.y,
          thing.bottom + reach - spot.y,
        ] as const
        if (ways[0] >= -0.5 || ways[1] <= 0.5 || ways[2] >= -0.5 || ways[3] <= 0.5) continue
        const shortest = ways.reduce((a, b) => (Math.abs(b) < Math.abs(a) ? b : a))
        if (shortest === ways[0] || shortest === ways[1]) push(spot, shortest, 0)
        else push(spot, 0, shortest)
      }
      const wish = people[i]!
      const [dx, dy] = [spot.x - wish.x, spot.y - wish.y]
      const away = Math.hypot(dx, dy)
      if (away > far(spot.r)) {
        spot.x = wish.x + (dx / away) * far(spot.r)
        spot.y = wish.y + (dy / away) * far(spot.r)
      }
      if (!inside[i]) return
      spot.x = between(reach + EDGE, spot.x, width - reach - EDGE)
      spot.y = between(reach + EDGE, spot.y, height - spot.r - NAME_BELOW - nameHeight - EDGE)
    })
    if (!moved) break
  }
  return spots
}

/** Where each name goes, or nothing where it would cover something. */
export function placeNames(
  spots: readonly Spot[],
  names: readonly Name[],
  blocked: readonly Rect[],
  width: number,
  height: number,
): ({ x: number; y: number } | null)[] {
  const around = ({ x, y, r }: Spot): Rect => ({
    left: x - r - RING,
    top: y - r - RING,
    right: x + r + RING,
    bottom: y + r + RING,
  })
  const taken = [...spots.map(around), ...blocked]
  const placed: ({ x: number; y: number } | null)[] = spots.map(() => null)
  const order = spots.map((_, i) => i).sort((a, b) => +names[b]!.keep - +names[a]!.keep || a - b)
  for (const i of order) {
    const [spot, { w, h, keep }] = [spots[i]!, names[i]!]
    // A name is never cut off at the side.
    const x = keep ? between(w / 2 + EDGE, spot.x, width - w / 2 - EDGE) : spot.x
    const at = (y: number): Rect => ({ left: x - w / 2, top: y, right: x + w / 2, bottom: y + h })
    const free = (rect: Rect) =>
      rect.left >= 0 &&
      rect.right <= width &&
      rect.top >= 0 &&
      rect.bottom <= height &&
      !taken.some((other) => touches(rect, other))
    const below = at(spot.y + spot.r + NAME_BELOW)
    const above = at(spot.y - spot.r - NAME_BELOW - h)
    const rect = free(below) ? below : keep ? (free(above) ? above : below) : null
    if (!rect) continue
    taken.push(rect)
    placed[i] = { x, y: rect.top }
  }
  return placed
}

/**
 * Where a label ends up. Words have a size that can be read, so in a small
 * window they can be wider than the author meant. Those that start inside the
 * frame stay inside it.
 */
export function labelPlace(
  [x, y]: readonly [number, number],
  [w, h]: readonly [number, number],
  align: 'left' | 'center' | 'right',
  /** Between the edge of the label and its words. */
  air: number,
  width: number,
  height: number,
): { rect: Rect; dx: number; dy: number } {
  const from = { left: x - air, center: x - w / 2, right: x - w + air }[align]
  const inside = x >= 0 && y >= 0 && x <= width && y <= height
  const left = inside ? between(EDGE, from, width - w - EDGE) : from
  const top = inside ? between(EDGE, y - h / 2, height - h - EDGE) : y - h / 2
  return {
    rect: { left, top, right: left + w, bottom: top + h },
    dx: left - from,
    dy: top - (y - h / 2),
  }
}
