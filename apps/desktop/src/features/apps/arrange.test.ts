import { expect, test } from 'vitest'
import { labelPlace, makeRoom, placeNames, touches, type Rect, type Spot } from './arrange'

const box = ({ x, y, r }: Spot): Rect => ({ left: x - r, top: y - r, right: x + r, bottom: y + r })
const apart = (a: Spot, b: Spot) => Math.hypot(a.x - b.x, a.y - b.y) - a.r - b.r

test('someone with room stays exactly where the author said', () => {
  const people = [
    { x: 100, y: 100, r: 20 },
    { x: 200.5, y: 100, r: 20 },
  ]
  expect(makeRoom(people, [], 400, 300, 26)).toEqual(people)
})

test('twenty people in one place all get room, and always the same', () => {
  const people = Array.from({ length: 20 }, () => ({ x: 380, y: 200, r: 16 }))
  const spots = makeRoom(people, [], 760, 480, 26)
  spots.forEach((a, i) => spots.slice(i + 1).forEach((b) => expect(apart(a, b)).toBeGreaterThan(0)))
  expect(makeRoom(people, [], 760, 480, 26)).toEqual(spots)
})

test('nobody stands on something to press, or leaves the frame', () => {
  const button = { left: 100, top: 100, right: 180, bottom: 150 }
  const [on, corner, outside] = makeRoom(
    [
      { x: 110, y: 120, r: 20 },
      { x: 2, y: 298, r: 20 },
      { x: -50, y: 50, r: 20 },
    ],
    [button],
    400,
    300,
    26,
  )
  expect(touches(box(on!), button)).toBe(false)
  expect(corner!.x).toBeGreaterThanOrEqual(20)
  expect(corner!.y + 20 + 26).toBeLessThanOrEqual(300)
  // The author put this one outside on purpose.
  expect(outside).toEqual({ x: -50, y: 50, r: 20 })
  // A floor that can be pressed is a place to stand.
  const floor = { left: 0, top: 0, right: 400, bottom: 300 }
  const spot = { x: 200, y: 150, r: 20 }
  expect(makeRoom([spot], [floor], 400, 300, 26)).toEqual([spot])
})

test('a name hides when it would cover something, except yours and those who talk', () => {
  const spots = [100, 146, 192].map((x) => ({ x, y: 100, r: 20 }))
  const name = { w: 60, h: 26, keep: false }
  const all = placeNames(spots, [name, name, name], [], 400, 300)
  expect(all.map(Boolean)).toEqual([true, false, true])
  const you = placeNames(spots, [name, { ...name, keep: true }, name], [], 400, 300)
  expect(you.map(Boolean)).toEqual([false, true, false])
  const label = { left: 60, top: 120, right: 140, bottom: 160 }
  const [above] = placeNames([spots[0]!], [{ ...name, keep: true }], [label], 400, 300)
  expect(above!.y).toBeLessThan(80)
})

test('words that start inside the frame stay inside it', () => {
  const place = (at: [number, number], align: 'left' | 'center' | 'right') =>
    labelPlace(at, [50, 20], align, 4, 200, 100)
  expect(place([100, 50], 'center')).toEqual({
    rect: { left: 75, top: 40, right: 125, bottom: 60 },
    dx: 0,
    dy: 0,
  })
  expect(place([20, 50], 'right')).toMatchObject({ rect: { left: 2, right: 52 }, dx: 28 })
  expect(place([190, 99], 'left')).toMatchObject({ rect: { right: 198, bottom: 98 } })
  expect(place([20, -5], 'right')).toMatchObject({ dx: 0, dy: 0 })
})
