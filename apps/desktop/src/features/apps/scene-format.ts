// A scene: a picture that an app describes and Sideband draws (#244). The author
// decides how it looks. Sideband puts people in it, keeps words readable and
// makes everything that can be pressed work with a keyboard and a screen reader.
//
// docs/plan/notes/scene-format.md describes the format for authors.
import { action, field, isRaw, kindOf, line, text, type Data, type Press, type Raw } from './check'

/** Moves, turns and resizes what is drawn at 0, 0. The same six numbers as in SVG. */
export type Matrix = readonly [number, number, number, number, number, number]
export type Box = readonly [x: number, y: number, w: number, h: number]

interface Placed {
  /** The author's id, or the place in the list. */
  key: string
  matrix: Matrix
  fade: number
  moves?: 'travel' | 'enter'
  /** How long it waits before it moves, and how long that takes. In milliseconds. */
  waits?: number
  takes?: number
}

/** How something moves. What is inside a group moves as the group does. */
type Moves = Pick<Placed, 'moves' | 'waits' | 'takes'>
const movesOf = ({ moves, waits, takes }: Moves): Moves =>
  moves ? { moves, ...(waits && { waits }), ...(takes && { takes }) } : {}

/** Something with a name that shows when someone points at it. */
export interface Touch {
  says: string
  more: string
  action?: Press
}

interface Paint {
  fill: string
  line: string
  thick: number
}

export type Shape = Placed & { touch?: Touch } & (
    | ({ kind: 'circle'; r: number } & Paint)
    | ({ kind: 'box'; w: number; h: number; round: number } & Paint)
    | ({ kind: 'path'; d: string } & Paint)
    | { kind: 'group'; shapes: Shape[] }
  )

/** Stands in front of every shape, upright and in a size that can be read. */
export type Front = Placed &
  (
    | {
        kind: 'label'
        text: string
        style: 'title' | 'strong' | 'note'
        /** Without one, Sideband picks what reads best. */
        color: string
        /** The height in the scene. Without one, it's the same in every window. */
        tall: number
        align: 'left' | 'center' | 'right'
      }
    /** Words in the place of a part that this version doesn't know. */
    | { kind: 'words'; text: string }
    /** `known` is what the author calls someone who isn't in the server any more. */
    | { kind: 'person'; user: string; wide: number; known: string; more: string; action?: Press }
  )

export interface Scene {
  title: string
  says: string
  /** What must always show. The rest of the scene fills the space around it. */
  shows: Box
  color: string
  shapes: Shape[]
  front: Front[]
}

const MAX_SHAPES = 1000
/** Words and people. Each of them is compared with everything near it. */
const MAX_FRONT = 200
const MAX_DEPTH = 20
const MAX_NUMBER = 100000
/** The longest that something waits, and the longest it moves. */
const MAX_MOVE_MS = 5000

const PLACE = ['id', 'x', 'y', 'turn', 'size', 'fade', 'moves', 'waits', 'takes', 'fallback']
const TOUCH = ['says', 'more', 'does', 'with', 'about']
const PAINT = ['fill', 'line', 'thick']
const FIELDS: Record<string, string[]> = {
  circle: [...PLACE, ...TOUCH, ...PAINT],
  box: [...PLACE, ...TOUCH, ...PAINT, 'round'],
  path: [...PLACE, ...TOUCH, ...PAINT],
  group: [...PLACE, ...TOUCH],
  label: [...PLACE, 'as', 'color', 'tall', 'align'],
  person: [...PLACE, 'wide', 'more', 'does', 'with', 'about'],
}
const PATH = /^\s*[Mm][MmLlHhVvCcSsQqTtAaZz\d\s,.eE+-]*$/
const COLOR = /^#(?:[\da-f]{3}|[\da-f]{6}|[\da-f]{8})$/i

export const STILL: Matrix = [1, 0, 0, 1, 0, 0]
/** First `b`, then `a`. */
export function join(a: Matrix, b: Matrix): Matrix {
  return [
    a[0] * b[0] + a[2] * b[1],
    a[1] * b[0] + a[3] * b[1],
    a[0] * b[2] + a[2] * b[3],
    a[1] * b[2] + a[3] * b[3],
    a[0] * b[4] + a[2] * b[5] + a[4],
    a[1] * b[4] + a[3] * b[5] + a[5],
  ]
}

function number(part: Raw, name: string, at: string, otherwise: number, least = -MAX_NUMBER) {
  const value = field(part, name) ?? otherwise
  if (typeof value !== 'number' || !(Math.abs(value) <= MAX_NUMBER))
    throw new Error(`${at}.${name} must be a number.`)
  if (value < least) throw new Error(`${at}.${name} can’t be less than ${least}.`)
  return value
}

function numbers(part: Raw, name: string, at: string, like: string): number[] {
  const value = field(part, name)
  const count = like.split(',').length
  if (
    !Array.isArray(value) ||
    value.length !== count ||
    !value.every((n) => typeof n === 'number' && Math.abs(n) <= MAX_NUMBER)
  )
    throw new Error(`${at}.${name} must be ${count} numbers: ${like}.`)
  return value as number[]
}

export function color(part: Raw, name: string, at: string): string {
  const value = text(part, name, at)
  if (value && !COLOR.test(value))
    throw new Error(`${at}.${name} must be a colour such as #ffcf70.`)
  return value
}

function oneOf<const T extends string>(part: Raw, name: string, at: string, options: readonly T[]) {
  const value = text(part, name, at)
  if (!value) return options[0]!
  const found = options.find((option) => option === value)
  if (!found) throw new Error(`${at}.${name} can’t be “${value}”.`)
  return found
}

/** Reads a scene. Throws, saying where, if something in it isn't allowed. */
export function checkScene(part: Raw, at: string, add: () => void): Scene {
  const front: Front[] = []
  const ids = new Set<string>()
  let shapes = 0

  /** What everything in the scene has. `middle` is what it turns around. */
  const place = (from: Raw, at: string, key: string, middle: readonly [number, number]): Placed => {
    const id = line(from, 'id', at, 100)
    if (id && ids.has(id)) throw new Error(`${at}.id is already used in this scene.`)
    ids.add(id)
    const [x, y] = [number(from, 'x', at, 0), number(from, 'y', at, 0)]
    const turn = (number(from, 'turn', at, 0) * Math.PI) / 180
    const size = number(from, 'size', at, 1, 0)
    const [cos, sin] = [Math.cos(turn) * size, Math.sin(turn) * size]
    const [mx, my] = middle
    const moves = text(from, 'moves', at)
    const time = (name: string) => Math.min(MAX_MOVE_MS, number(from, name, at, 0, 0))
    const [waits, takes] = [time('waits'), time('takes')]
    return {
      key: id ? `id ${id}` : key,
      matrix: [cos, sin, -sin, cos, x + mx - cos * mx + sin * my, y + my - sin * mx - cos * my],
      fade: Math.min(1, number(from, 'fade', at, 1, 0)),
      // An unknown reason means a newer app. It shows without moving.
      ...(moves === 'travel' || moves === 'enter' ? movesOf({ moves, waits, takes }) : {}),
    }
  }

  const paint = (from: Raw, at: string): Paint => {
    const [fill, stroke] = [color(from, 'fill', at), color(from, 'line', at)]
    if (!fill && !stroke) throw new Error(`${at} needs a fill or a line.`)
    return { fill, line: stroke, thick: number(from, 'thick', at, 1, 0) }
  }

  const touch = (from: Raw, at: string, inside: boolean): { touch?: Touch } => {
    const says = line(from, 'says', at, 80)
    const more = line(from, 'more', at, 120)
    const does = action(from, at)
    if (!says) {
      if (does) throw new Error(`${at} does something, so it needs a name in says.`)
      if (more) throw new Error(`${at} has more to say, so it needs a name in says.`)
      return {}
    }
    if (inside) throw new Error(`${at}.says is inside something that already has a name.`)
    return { touch: { says, more, ...(does && { action: does }) } }
  }

  const list = (
    parts: Data,
    at: string,
    path: string,
    outer: { matrix: Matrix; fade: number } & Moves,
    inside: boolean,
    depth: number,
  ): Shape[] => {
    if (!Array.isArray(parts)) throw new Error(`${at} must be a list.`)
    if (depth > MAX_DEPTH) throw new Error(`${at} is nested too deep.`)
    return parts.flatMap((part, index) => {
      if (part === null || typeof part === 'boolean') return []
      add()
      if (++shapes > MAX_SHAPES)
        throw new Error(`A scene can have ${MAX_SHAPES.toLocaleString('en')} shapes.`)
      return one(part, `${at}[${index}]`, `${path}.${index}`) ?? []
    })

    function one(part: Data, at: string, key: string): Shape | undefined {
      if (!isRaw(part)) throw new Error(`${at} must be a shape, such as { circle: 10 }.`)
      const stand = (placed: Placed, what: DistributiveOmit<Front, keyof Placed>) => {
        if (front.length >= MAX_FRONT)
          throw new Error(`A scene can have ${MAX_FRONT} labels and people.`)
        front.push({
          ...what,
          key: placed.key,
          matrix: join(outer.matrix, placed.matrix),
          fade: outer.fade * placed.fade,
          ...movesOf(placed.moves ? placed : outer),
        })
        return undefined
      }

      const kind = kindOf(part, FIELDS)
      const extra = Object.keys(part).find((name) => name !== kind && !FIELDS[kind]?.includes(name))
      if (!kind || extra) {
        const fallback = line(part, 'fallback', at, 200)
        if (fallback) return stand(place(part, at, key, [0, 0]), { kind: 'words', text: fallback })
        if (!kind) throw new Error(`${at} must be one circle, box, path, group, label or person.`)
        throw new Error(`${at} can’t have “${extra}”.`)
      }

      switch (kind) {
        case 'circle': {
          const r = number(part, 'circle', at, 0, 0)
          const placed = place(part, at, key, [0, 0])
          return { ...placed, ...touch(part, at, inside), kind, r, ...paint(part, at) }
        }
        case 'box': {
          const [w, h] = numbers(part, 'box', at, '[width, height]') as [number, number]
          if (w < 0 || h < 0) throw new Error(`${at}.box can’t be less than 0.`)
          const placed = place(part, at, key, [w / 2, h / 2])
          const round = number(part, 'round', at, 0, 0)
          return { ...placed, ...touch(part, at, inside), kind, w, h, round, ...paint(part, at) }
        }
        case 'path': {
          const d = text(part, 'path', at)
          if (!PATH.test(d)) throw new Error(`${at}.path must be an SVG path, such as M0 0L10 5Z.`)
          const placed = place(part, at, key, [0, 0])
          return { ...placed, ...touch(part, at, inside), kind, d, ...paint(part, at) }
        }
        case 'group': {
          const placed = place(part, at, key, [0, 0])
          const touched = touch(part, at, inside)
          const own = {
            matrix: join(outer.matrix, placed.matrix),
            fade: outer.fade * placed.fade,
            ...movesOf(placed.moves ? placed : outer),
          }
          const within = inside || !!touched.touch
          const inner = list(field(part, 'group'), `${at}.group`, key, own, within, depth + 1)
          return inner.length ? { ...placed, ...touched, kind, shapes: inner } : undefined
        }
        case 'label': {
          const words = line(part, 'label', at, 200)
          return words
            ? stand(place(part, at, key, [0, 0]), {
                kind,
                text: words,
                style: oneOf(part, 'as', at, ['strong', 'title', 'note']),
                color: color(part, 'color', at),
                tall: number(part, 'tall', at, 0, 0),
                align: oneOf(part, 'align', at, ['center', 'left', 'right']),
              })
            : undefined
        }
        case 'person': {
          const user = text(part, 'person', at)
          if (!user) return undefined
          const does = action(part, at)
          const more = line(part, 'more', at, 120)
          // Sideband writes the name, so pressing it can't look like something else.
          if (does && !more) throw new Error(`${at} does something, so say what in more.`)
          return stand(place(part, at, key, [0, 0]), {
            kind,
            user,
            wide: number(part, 'wide', at, 40, 1),
            known: line(part, 'fallback', at, 80),
            more,
            ...(does && { action: does }),
          })
        }
      }
    }
  }

  const title = line(part, 'title', at, 60)
  const says = line(part, 'says', at, 500)
  if (!title) throw new Error(`${at} needs a title.`)
  if (!says)
    throw new Error(`${at} needs says: what the picture shows, for those who can’t see it.`)
  const shows = numbers(part, 'shows', at, '[left, top, width, height]') as unknown as Box
  if (!(shows[2] > 0 && shows[3] > 0))
    throw new Error(`${at}.shows must have a width and a height.`)
  const background = color(part, 'color', at)
  const drawn = list(field(part, 'scene'), `${at}.scene`, '', { matrix: STILL, fade: 1 }, false, 0)
  return { title, says, shows, color: background, shapes: drawn, front }
}

type DistributiveOmit<T, K extends PropertyKey> = T extends unknown ? Omit<T, K> : never
