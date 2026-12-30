// Draws a scene that an app describes (#244). Shapes are SVG. People, words and
// everything that can be pressed are ordinary elements on top, so that they
// stay sharp, readable and reachable. The app gets nothing back but presses.
import {
  createContext,
  memo,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
} from 'react'
import { initials } from '../../lib/initials'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import { labelPlace, makeRoom, placeNames, type Rect, type Spot } from './arrange'
import { over, readable, readColor, type Color } from './contrast'
import { usePeople, type PersonHere } from './people'
import { FAILED, type Presses } from './presses'
import {
  join,
  STILL,
  type Front,
  type Matrix,
  type Scene as SceneOf,
  type Shape,
} from './scene-format'
import './scene.css'

type Kind<K extends Front['kind']> = Extract<Front, { kind: K }>
type Thing = Shape & { touch: NonNullable<Shape['touch']> }

interface SceneProps {
  server: string
  scene: SceneOf
  /** Tells this scene's presses from others in the same view. */
  at: string
  presses: Presses
  /** Opens someone's usual profile card. */
  openProfile: (user: string) => void
}

/** What was measured, all in pixels from the corner of the frame. */
interface Layout {
  things: Map<string, Rect>
  people: Map<string, Spot>
  names: Map<string, { x: number; y: number }>
  words: Map<string, Look>
}
/** How a label is drawn, and how far it moves to stay inside the frame. */
interface Look {
  color: string
  plate?: string
  dx: number
  dy: number
}
const EMPTY: Layout = { things: new Map(), people: new Map(), names: new Map(), words: new Map() }

const [SMALLEST, LARGEST] = [24, 96]
/** How high a name is. */
const NAME = 26
const PLAIN: Color = [20, 24, 29, 1]
/** How long something that moves is on its way. scene.css has the same. */
const TRAVEL_MS = 700

const reduced = () => window.matchMedia?.('(prefers-reduced-motion: reduce)')
const watchMotion = (changed: () => void) => {
  const query = reduced()
  query?.addEventListener('change', changed)
  return () => query?.removeEventListener('change', changed)
}

// Words get another size once their font has loaded.
let fonts = 0
const watchFonts = (changed: () => void) => {
  const loaded = () => {
    fonts++
    changed()
  }
  document.fonts?.addEventListener('loadingdone', loaded)
  return () => document.fonts?.removeEventListener('loadingdone', loaded)
}

export const Scene = memo(function Scene({ server, scene, at, presses, openProfile }: SceneProps) {
  const frame = useRef<HTMLDivElement>(null)
  const drawing = useRef<SVGSVGElement>(null)
  const [size, setSize] = useState({ width: 0, height: 0 })
  const [layout, setLayout] = useState(EMPTY)
  const [pointed, setPointed] = useState('')
  const [focused, setFocused] = useState('')
  const [chosen, setChosen] = useState('')
  // After Escape, the next Tab goes past the scene.
  const [left, setLeft] = useState(false)
  const still = useSyncExternalStore(watchMotion, () => reduced()?.matches ?? false)
  const font = useSyncExternalStore(watchFonts, () => fonts)
  const { moving, trails } = useMovement(scene, still, size)
  const { things, byKey, around } = useMemo(() => findThings(scene.shapes), [scene])

  const [x0, y0, w, h] = scene.shows
  const scale = Math.min(size.width / w, size.height / h)
  const people = useMemo(
    () => scene.front.filter((item): item is Kind<'person'> => item.kind === 'person'),
    [scene],
  )
  const who = usePeople(server, people)

  useLayoutEffect(() => {
    const element = frame.current!
    const observer = new ResizeObserver(() => {
      const { clientWidth: width, clientHeight: height } = element
      setSize((old) => (old.width === width && old.height === height ? old : { width, height }))
    })
    const { clientWidth: width, clientHeight: height } = element
    setSize({ width, height })
    observer.observe(element)
    return () => observer.disconnect()
  }, [])

  // Where things are is only known once the browser has drawn them. The result
  // is used before anything shows.
  useLayoutEffect(() => {
    if (size.width > 0)
      setLayout(
        measure(frame.current!, drawing.current!, { scene, things, people, who, size, scale }),
      )
  }, [scene, things, people, who, size, scale, moving, font])

  // From left to right, then from top to bottom.
  const sorted = useMemo(() => {
    const middle = (rect?: Rect) =>
      rect ? [(rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2] : [0, 0]
    return [
      ...things.map((thing) => ({ key: thing.key, at: middle(layout.things.get(thing.key)) })),
      ...people.map(({ key }) => {
        const spot = layout.people.get(key)
        return { key, at: spot ? [spot.x, spot.y] : [0, 0] }
      }),
    ].sort((a, b) => a.at[0]! - b.at[0]! || a.at[1]! - b.at[1]!)
  }, [things, people, layout])
  const stops = useCalmOrder(sorted, moving)
  const first = stops.some(({ key }) => key === chosen) ? chosen : stops[0]?.key
  useKeptFocus(frame, focused, stops)

  const act = (key: string) => {
    const person = people.find((item) => item.key === key)
    const does = person ? person.action : byKey.get(key)?.touch.action
    if (does) presses.press(at + key, does)
    else if (person && who.get(key)?.member) openProfile(person.user)
  }
  const keys = (event: KeyboardEvent) => {
    const index = stops.findIndex(({ key }) => key === focused)
    if (index < 0) return
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key]
    const next = step
      ? stops[(index + step + stops.length) % stops.length]
      : { Home: stops[0], End: stops.at(-1) }[event.key]
    if (next) {
      setChosen(next.key)
      focusStop(frame.current!, next.key)
    } else if (event.key === 'Escape') {
      setLeft(true)
      frame.current!.focus({ preventScroll: true })
    } else return
    event.preventDefault()
    event.stopPropagation()
  }

  // Pointing wins over the keyboard. A press that isn't settled stays in view.
  const shown = new Set([pointed || focused].filter(Boolean))
  for (const { key } of stops) if (presses.state(at + key)) shown.add(key)
  // Pointing only marks what is there to be read. What can be pressed says so.
  const marked = [focused, byKey.get(pointed)?.touch.action ? '' : pointed]
  const place = (matrix: Matrix) =>
    [
      (size.width - w * scale) / 2 + (matrix[4] - x0) * scale,
      (size.height - h * scale) / 2 + (matrix[5] - y0) * scale,
    ] as const

  return (
    <div
      ref={frame}
      className="scene"
      role="group"
      aria-label={scene.title}
      tabIndex={-1}
      // An app's picture keeps its colours in light mode, and so do the names in it.
      data-scheme="dark"
      data-moving={moving || undefined}
      data-measured={size.width > 0 || undefined}
      style={{ background: scene.color || undefined, '--shape': `${w} / ${h}` } as CSSProperties}
      onKeyDown={keys}
      onBlur={(event) => event.target === frame.current && setLeft(false)}
      onPointerLeave={() => setPointed('')}
    >
      <p className="sr-only">
        {scene.says} {whoIsHere(who)}
      </p>
      <svg
        ref={drawing}
        viewBox={scene.shows.join(' ')}
        aria-hidden="true"
        onPointerOver={(event) => setPointed(keyAt(event.target))}
        onClick={(event) => {
          const key = keyAt(event.target)
          if (key) act(key)
        }}
      >
        <Fresh value={size.width > 0}>
          <Shapes shapes={scene.shapes} />
        </Fresh>
        {trails.map(({ key, from, to }) => (
          <path key={key} className="scene-trail" d={`M${from.join(' ')}L${to.join(' ')}`} />
        ))}
        {marked.map((key, i) => {
          const thing = byKey.get(key)
          const rect = layout.things.get(key)
          if (!thing || !rect || (i && key === focused)) return null
          const [x, y] = [
            x0 + (rect.left - (size.width - w * scale) / 2) / scale,
            y0 + (rect.top - (size.height - h * scale) / 2) / scale,
          ]
          const area = {
            x: x - AIR / scale,
            y: y - AIR / scale,
            width: (rect.right - rect.left + 2 * AIR) / scale,
            height: (rect.bottom - rect.top + 2 * AIR) / scale,
          }
          return <Outline key={i} {...{ thing, area, scale }} outer={around.get(key)!} focus={!i} />
        })}
      </svg>
      <div className="scene-front">
        <Fresh value={size.width > 0}>
          {scene.front.map((item) => {
            if (item.kind === 'person') return null
            const [x, y] = place(item.matrix)
            return (
              <Words key={item.key} {...{ item, x, y, scale }} look={layout.words.get(item.key)} />
            )
          })}
          {stops.map(({ key }) => {
            const common = {
              tabIndex: key === first && !left ? 0 : -1,
              'data-stop': key,
              onClick: () => act(key),
              onFocus: (event: React.FocusEvent) => {
                setChosen(key)
                // A press with the mouse shows its name by pointing.
                if (event.currentTarget.matches(':focus-visible')) setFocused(key)
              },
              onBlur: () => setFocused(''),
            }
            const thing = byKey.get(key)
            if (thing) {
              const { says, more, action } = thing.touch
              const rect = layout.things.get(key)
              return (
                <button
                  key={key}
                  type="button"
                  {...common}
                  // A detail is only there to be read.
                  role={action ? undefined : 'img'}
                  className="scene-thing"
                  aria-label={more ? `${says}, ${more}` : says}
                  aria-disabled={action && presses.blocked(at + key) ? true : undefined}
                  style={rect && boxOf(rect)}
                />
              )
            }
            const item = people.find((person) => person.key === key)!
            const person = who.get(key)!
            const spot = layout.people.get(key)
            return (
              <Person
                key={key}
                {...{ server, item, person, common }}
                spot={spot ?? { x: 0, y: 0, r: 20 }}
                name={layout.names.get(key)}
                pointed={pointed === key}
                details={shown.has(key)}
                point={setPointed}
                openProfile={openProfile}
                state={presses.state(at + key)}
              />
            )
          })}
        </Fresh>
        {[...shown].map((key) => {
          const thing = byKey.get(key)
          const spot = layout.people.get(key)
          const state = presses.state(at + key)
          if (thing) {
            const rect = layout.things.get(key)
            if (!rect) return null
            const { says, more } = thing.touch
            return <Plate key={key} {...{ rect, size, says, more, state }} />
          }
          const person = who.get(key)
          if (!person || !spot || layout.names.has(key)) return null
          const { x, y, r } = spot
          const rect = { left: x - r, top: y - r - 3, right: x + r, bottom: y + r }
          const more = people.find((item) => item.key === key)!.more
          return <Plate key={key} {...{ rect, size, says: person.title, more, state }} />
        })}
      </div>
    </div>
  )
})

// Shapes -------------------------------------------------------------------

/** Whether something that shows now has just arrived, or was there from the start. */
const Arriving = createContext(false)
const Fresh = Arriving.Provider
function useArrived({ moves }: Pick<Shape, 'moves'>) {
  const later = useContext(Arriving)
  const [arrived, setArrived] = useState(later)
  return {
    'data-moves': moves,
    'data-arrived': (moves === 'enter' && arrived) || undefined,
    // Only once, also if the element gets another place in the page.
    onAnimationEnd: (event: React.AnimationEvent) => {
      if (event.target === event.currentTarget) setArrived(false)
    },
  }
}

/** The author's own times. Without them, scene.css has the usual ones. */
const timing = ({ waits, takes }: Pick<Shape, 'waits' | 'takes'>) =>
  ({
    ...(waits && { '--waits': `${waits}ms` }),
    ...(takes && { '--takes': `${takes}ms`, '--pace': 'cubic-bezier(0.25, 0.4, 0.5, 1)' }),
  }) as CSSProperties

const Shapes = memo(function Shapes({ shapes }: { shapes: Shape[] }) {
  return shapes.map((shape) => <OneShape key={shape.key} shape={shape} />)
})

function OneShape({ shape }: { shape: Shape }) {
  const { matrix, fade, moves, touch, kind } = shape
  const arrival = useArrived(shape)
  const common = {
    // As a style and not as an attribute, so that it can move there.
    style: {
      ...(matrix.some((n, i) => n !== STILL[i]) || moves
        ? { transform: `matrix(${matrix.join(',')})` }
        : {}),
      ...(fade < 1 && { opacity: fade }),
      ...timing(shape),
    },
    ...arrival,
    'data-thing': touch && shape.key,
    'data-presses': (touch?.action && true) || undefined,
  }
  if (kind === 'group')
    return (
      <g {...common}>
        <Shapes shapes={shape.shapes} />
      </g>
    )
  const paint = {
    ...common,
    'data-shape': '',
    fill: shape.fill || 'none',
    stroke: shape.line || undefined,
    strokeWidth: shape.line ? shape.thick : undefined,
  }
  switch (kind) {
    case 'circle':
      return <circle {...paint} r={shape.r} />
    case 'box':
      return <rect {...paint} width={shape.w} height={shape.h} rx={shape.round || undefined} />
    case 'path':
      return <path {...paint} d={shape.d} strokeLinejoin="round" strokeLinecap="round" />
  }
}

const keyAt = (target: EventTarget) =>
  (target as Element).closest('[data-thing]')?.getAttribute('data-thing') ?? ''

function findThings(shapes: Shape[]) {
  const things: Thing[] = []
  /** Where the group is that each one is in. */
  const around = new Map<string, Matrix>()
  const look = (list: Shape[], outer: Matrix) => {
    for (const shape of list)
      if (shape.touch) {
        things.push(shape as Thing)
        around.set(shape.key, outer)
      } else if (shape.kind === 'group') look(shape.shapes, join(outer, shape.matrix))
  }
  look(shapes, STILL)
  return { things, byKey: new Map(things.map((thing) => [thing.key, thing])), around }
}

/** Room for an outline, in pixels. */
const AIR = 8

/** A line around something that has exactly its shape, also when that is many parts. */
function Outline({
  thing,
  outer,
  area,
  scale,
  focus,
}: {
  thing: Thing
  outer: Matrix
  area: { x: number; y: number; width: number; height: number }
  scale: number
  focus: boolean
}) {
  const id = useId()
  const matrix = `matrix(${outer.join(',')})`
  const around = (wide: number) => <Edges shape={thing} wide={(2 * wide) / scale / sizeOf(outer)} />
  return (
    <g className="scene-outline" data-focus={focus || undefined}>
      {/* Only what is outside the shape shows. */}
      <mask id={id} maskUnits="userSpaceOnUse" {...area}>
        <rect {...area} fill="white" stroke="none" />
        <g transform={matrix} fill="black" stroke="black">
          <Edges shape={thing} wide={0} />
        </g>
      </mask>
      <g mask={`url(#${id})`}>
        <g transform={matrix}>
          {focus && <g data-outer="">{around(5)}</g>}
          {around(focus ? 3 : 2)}
        </g>
      </g>
    </g>
  )
}

const sizeOf = ([a, b]: Matrix) => Math.hypot(a, b) || 1

/** Every edge in a shape, with a line that is `wide` more than it has itself. */
function Edges({ shape, wide }: { shape: Shape; wide: number }): ReactNode {
  const { kind, matrix } = shape
  const transform = `matrix(${matrix.join(',')})`
  const own = wide / sizeOf(matrix)
  if (kind === 'group')
    return (
      <g transform={transform}>
        {shape.shapes.map((part) => (
          <Edges key={part.key} shape={part} wide={own} />
        ))}
      </g>
    )
  const line = {
    transform,
    // Without a colour inside, only the line itself is part of it.
    fill: shape.fill ? undefined : 'none',
    strokeWidth: (shape.line ? shape.thick : 0) + own,
    strokeLinejoin: 'round',
    strokeLinecap: 'round',
  } as const
  switch (kind) {
    case 'circle':
      return <circle {...line} r={shape.r} />
    case 'box':
      return <rect {...line} width={shape.w} height={shape.h} rx={shape.round || undefined} />
    case 'path':
      return <path {...line} d={shape.d} />
  }
}

// Words and people -----------------------------------------------------------

function Words({
  item,
  x,
  y,
  scale,
  look,
}: {
  item: Kind<'label'> | Kind<'words'>
  x: number
  y: number
  scale: number
  look?: Look
}) {
  const arrival = useArrived(item)
  const label = item.kind === 'label'
  const tall = label && item.tall * scale * Math.hypot(item.matrix[0], item.matrix[1])
  return (
    <span
      className={label ? 'scene-label' : 'scene-words'}
      // The author's summary says it better. Words that replace something don't
      // stand in any summary.
      aria-hidden={label || undefined}
      dir="auto"
      data-key={item.key}
      data-style={label ? item.style : undefined}
      data-align={label ? item.align : 'center'}
      {...arrival}
      style={{
        transform: `translate(${x + (look?.dx ?? 0)}px, ${y + (look?.dy ?? 0)}px)`,
        opacity: item.fade < 1 ? item.fade : undefined,
        ...(tall ? { fontSize: Math.max(12, tall) } : {}),
        ...timing(item),
      }}
    >
      <span style={{ color: look?.color, background: look?.plate }}>{item.text}</span>
    </span>
  )
}

function Person({
  server,
  item,
  person,
  spot,
  name,
  pointed,
  details,
  point,
  openProfile,
  state,
  common,
}: {
  server: string
  item: Kind<'person'>
  person: PersonHere
  spot: Spot
  name?: { x: number; y: number }
  pointed: boolean
  /** Someone points at them, or reached them with the keyboard. */
  details: boolean
  point: (key: string) => void
  openProfile: (user: string) => void
  state: ReturnType<Presses['state']>
  common: object
}) {
  const moves = useArrived(item)
  const { x, y, r } = spot
  const more = details && (sayState(state) || item.more)
  const opacity = item.fade < 1 ? item.fade : undefined
  return (
    <>
      <button
        type="button"
        {...common}
        {...moves}
        className="scene-person"
        aria-label={[person.title, person.talks && 'talking', item.more].filter(Boolean).join(', ')}
        aria-haspopup={person.member && !item.action ? 'dialog' : undefined}
        data-talks={person.talks || undefined}
        data-left={!person.member || undefined}
        data-pointed={pointed || undefined}
        style={{
          transform: `translate(${x - r}px, ${y - r}px)`,
          width: 2 * r,
          height: 2 * r,
          fontSize: Math.max(11, r * 0.7),
          opacity,
          ...timing(item),
        }}
        onPointerEnter={() => point(item.key)}
        onPointerLeave={() => point('')}
        onContextMenu={(event) => {
          event.preventDefault()
          if (person.member) openProfile(item.user)
        }}
      >
        {person.member ? (
          <ParticipantAvatar
            server={server}
            user={item.user}
            name={person.name}
            avatar={person.member.avatar}
          />
        ) : (
          <span aria-hidden="true">{initials(person.name)}</span>
        )}
      </button>
      <span
        className="scene-name"
        aria-hidden="true"
        dir="auto"
        data-name={item.key}
        data-hidden={!name || undefined}
        {...moves}
        style={{
          transform: `translate(${name?.x ?? x}px, ${name?.y ?? y}px)`,
          opacity,
          ...timing(item),
        }}
      >
        <span>
          <strong>{person.title}</strong>
          {name && more && <small data-failed={state === 'failed' || undefined}>{more}</small>}
        </span>
      </span>
    </>
  )
}

const list = new Intl.ListFormat('en-GB', { type: 'conjunction' })
function whoIsHere(who: Map<string, PersonHere>) {
  const here = [...who.values()].filter((person) => person.member)
  const names = here.filter((person) => !person.you).map((person) => person.name)
  const you = here.some((person) => person.you)
  const count = names.length + +you
  if (!count) return ''
  if (count > 5) return `${count} people are here.`
  if (you && !names.length) return 'You are here.'
  return `${list.format(you ? [...names, 'you'] : names)} ${count > 1 ? 'are' : 'is'} here.`
}

// Names of things ------------------------------------------------------------

const sayState = (state: ReturnType<Presses['state']>) =>
  state === 'waiting' ? 'Sending…' : state === 'failed' ? FAILED : ''

/** The name of what someone points at, above it and never outside the frame. */
function Plate({
  rect,
  size,
  says,
  more,
  state,
}: {
  rect: Rect
  size: { width: number; height: number }
  says: string
  more: string
  state: ReturnType<Presses['state']>
}) {
  const plate = useRef<HTMLDivElement>(null)
  const second = sayState(state) || more
  useLayoutEffect(() => {
    const element = plate.current!
    const { offsetWidth: w, offsetHeight: h } = element
    const x = (rect.left + rect.right) / 2 - w / 2
    const above = rect.top - h - 9
    const below = rect.bottom + 9
    const covers = 4 + h > rect.top + (rect.bottom - rect.top) / 2
    const y = above >= 4 ? above : covers && below + h + 4 <= size.height ? below : 4
    element.style.transform = `translate(${Math.max(4, Math.min(x, size.width - w - 4))}px, ${y}px)`
  }, [rect, size, says, second])
  return (
    <div ref={plate} className="scene-plate" aria-hidden="true" dir="auto">
      <strong>{says}</strong>
      {second && <small data-failed={state === 'failed' || undefined}>{second}</small>}
    </div>
  )
}

const boxOf = ({ left, top, right, bottom }: Rect): CSSProperties => ({
  transform: `translate(${left}px, ${top}px)`,
  width: right - left,
  height: bottom - top,
})

function focusStop(frame: HTMLElement, key: string) {
  const stop = [...frame.querySelectorAll<HTMLElement>('[data-stop]')].find(
    (element) => element.dataset.stop === key,
  )
  stop?.focus({ preventScroll: true })
}

/** A new picture can put things in another order, and moving one takes its focus away. */
function useKeptFocus(
  frame: React.RefObject<HTMLDivElement | null>,
  focused: string,
  stops: { key: string }[],
) {
  const last = useRef('')
  useEffect(() => {
    last.current = focused
  }, [focused])
  useLayoutEffect(() => {
    const lost = document.activeElement === document.body || !document.activeElement
    if (last.current && lost && stops.some(({ key }) => key === last.current))
      focusStop(frame.current!, last.current)
  }, [frame, stops])
}

/**
 * An element that changes place in the page stops moving at once. So the order
 * waits until nothing moves, and what is new goes last until then.
 */
function useCalmOrder<T extends { key: string }>(sorted: T[], moving: boolean) {
  const [order, setOrder] = useState<string[]>([])
  if (!moving && (order.length !== sorted.length || sorted.some(({ key }, i) => key !== order[i])))
    setOrder(sorted.map(({ key }) => key))
  return useMemo(() => {
    if (!moving) return sorted
    const at = new Map(order.map((key, i) => [key, i]))
    const place = ({ key }: T) => at.get(key) ?? order.length
    return [...sorted].sort((a, b) => place(a) - place(b))
  }, [sorted, moving, order])
}

// Movement -------------------------------------------------------------------

type Point = readonly [number, number]

/** How long it takes before everything in a new picture is in its place. */
function longest({ shapes, front }: SceneOf): number {
  const time = ({ moves, waits = 0, takes = TRAVEL_MS }: Shape | Front) =>
    moves ? waits + takes : 0
  const all = (list: Shape[]): number =>
    list.reduce(
      (most, shape) => Math.max(most, time(shape), shape.kind === 'group' ? all(shape.shapes) : 0),
      TRAVEL_MS,
    )
  return front.reduce((most, item) => Math.max(most, time(item)), all(shapes))
}

/** Where everything is that travels. */
function travellers(scene: SceneOf) {
  const found = new Map<string, Point>()
  const look = (shapes: Shape[], outer: Matrix) => {
    for (const shape of shapes) {
      const matrix = join(outer, shape.matrix)
      if (shape.moves === 'travel') {
        const [x, y] = shape.kind === 'box' ? [shape.w / 2, shape.h / 2] : [0, 0]
        const middle = join(matrix, [1, 0, 0, 1, x, y])
        found.set(shape.key, [middle[4], middle[5]])
      }
      if (shape.kind === 'group') look(shape.shapes, matrix)
    }
  }
  look(scene.shapes, STILL)
  for (const { key, moves, matrix } of scene.front)
    if (moves === 'travel') found.set(key, [matrix[4], matrix[5]])
  return found
}

/**
 * Things only move when the app sends a new picture, and not when the window
 * changes size: then everything is where it belongs at once. With reduced motion they are in their new place at once, and a
 * trail shows where they came from.
 */
function useMovement(scene: SceneOf, still: boolean, size: object) {
  const [drawn, setDrawn] = useState(scene)
  const [travelling, setMoving] = useState(false)
  const [trails, setTrails] = useState<{ key: string; from: Point; to: Point }[]>([])
  let moving = travelling
  if (drawn !== scene) {
    moving = !still
    setDrawn(scene)
    setMoving(!still)
    const before = travellers(drawn)
    setTrails(
      !still
        ? []
        : [...travellers(scene)].flatMap(([key, to]) => {
            const from = before.get(key)
            const far = from && Math.hypot(to[0] - from[0], to[1] - from[1]) > 0.5
            return far ? [{ key, from, to }] : []
          }),
    )
  }
  const [sized, setSized] = useState(size)
  if (sized !== size) {
    moving = false
    setSized(size)
    setMoving(false)
  }
  useEffect(() => {
    if (!moving) return
    const timer = window.setTimeout(() => setMoving(false), longest(scene) + 50)
    return () => window.clearTimeout(timer)
  }, [moving, scene])
  return { moving, trails }
}

// Measuring ------------------------------------------------------------------

function measure(
  frame: HTMLElement,
  drawing: SVGSVGElement,
  {
    scene,
    things,
    people,
    who,
    size: { width, height },
    scale,
  }: {
    scene: SceneOf
    things: Thing[]
    people: Kind<'person'>[]
    who: Map<string, PersonHere>
    size: { width: number; height: number }
    scale: number
  },
): Layout {
  const corner = drawing.getBoundingClientRect()
  const rectOf = (element: Element): Rect => {
    const { left, top, right, bottom } = element.getBoundingClientRect()
    return {
      left: left - corner.left,
      top: top - corner.top,
      right: right - corner.left,
      bottom: bottom - corner.top,
    }
  }

  const rects = new Map<string, Rect>()
  if (things.length)
    for (const element of drawing.querySelectorAll('[data-thing]'))
      rects.set(element.getAttribute('data-thing')!, rectOf(element))
  const pressable = things.flatMap(({ key, touch }) => (touch.action && rects.get(key)) || [])

  const [left, top, w, h] = scene.shows
  const place = (matrix: Matrix) =>
    [
      (width - w * scale) / 2 + (matrix[4] - left) * scale,
      (height - h * scale) / 2 + (matrix[5] - top) * scale,
    ] as const
  const texts = new Map(
    scene.front.flatMap((item) => (item.kind === 'label' ? [[item.key, item]] : [])),
  )
  const labels = [...frame.querySelectorAll<HTMLElement>('.scene-label')].flatMap((element) => {
    const item = texts.get(element.dataset.key!)
    if (!item) return []
    const text = element.firstElementChild as HTMLElement
    const size = [text.offsetWidth, text.offsetHeight] as const
    const air = 0.3 * parseFloat(getComputedStyle(element).fontSize)
    return [
      { key: item.key, ...labelPlace(place(item.matrix), size, item.align, air, width, height) },
    ]
  })
  const names = new Map(
    [...frame.querySelectorAll<HTMLElement>('[data-name]')].map((element) => {
      return [element.dataset.name!, element.querySelector('strong')!.offsetWidth + 22] as const
    }),
  )

  const wishes = people.map(({ matrix, wide }) => {
    const wanted = wide * scale * Math.hypot(matrix[0], matrix[1])
    const [x, y] = place(matrix)
    return {
      x,
      y,
      r: Math.max(SMALLEST, Math.min(LARGEST, wanted)) / 2,
    }
  })
  const spots = makeRoom(wishes, pressable, width, height, NAME)
  const plates = people.map(({ key }) => {
    const person = who.get(key)
    return { w: names.get(key) ?? 0, h: NAME, keep: !!person?.you || !!person?.talks }
  })
  const blocked = [...pressable, ...labels.map(({ rect }) => rect)]
  const placed = placeNames(spots, plates, blocked, width, height)

  return {
    things: rects,
    people: new Map(people.map(({ key }, i) => [key, spots[i]!])),
    names: new Map(people.flatMap(({ key }, i) => (placed[i] ? [[key, placed[i]] as const] : []))),
    words: readableWords(scene, drawing, labels, corner),
  }
}

/**
 * How much work finding what is behind the labels may be. An app could
 * otherwise make a scene that takes many seconds. Ordinary scenes use a few
 * hundred.
 */
const MOST_WORK = 6000

/** Finds what is behind each label, and how to draw it so that it can be read. */
function readableWords(
  scene: SceneOf,
  drawing: SVGSVGElement,
  labels: { key: string; rect: Rect; dx: number; dy: number }[],
  corner: DOMRect,
) {
  const words = new Map<string, Look>()
  if (!labels.length) return words
  const base = scene.color ? over(readColor(scene.color), PLAIN) : PLAIN
  const colors = new Map(
    scene.front.flatMap((item) => (item.kind === 'label' ? [[item.key, item.color]] : [])),
  )
  // The one in front first.
  const shapes = [...drawing.querySelectorAll<SVGGeometryElement>('[data-shape]')]
    .map((element) => ({ element, box: element.getBoundingClientRect(), read: once(readShape) }))
    .reverse()
  let work = 0
  for (const { key, rect, dx, dy } of labels) {
    const [left, top] = [rect.left + corner.left, rect.top + corner.top]
    const [right, bottom] = [rect.right + corner.left, rect.bottom + corner.top]
    const near = shapes.filter(
      ({ box }) => box.left < right && box.right > left && box.top < bottom && box.bottom > top,
    )
    /** Every paint at a point, down to the first that nothing shows through. */
    const behind = (point: DOMPoint) => {
      const paints: Color[] = []
      for (const { element, read } of near) {
        const { inverse, line, fill, cost } = read(element)
        if (!inverse) continue
        const local = point.matrixTransform(inverse)
        for (const [color, hits] of [
          [line, () => element.isPointInStroke(local)],
          [fill, () => element.isPointInFill(local)],
        ] as const) {
          if (!color || work > MOST_WORK) continue
          work += cost
          if (!hits()) continue
          paints.push(color)
          if (color[3] === 1) return paints
        }
      }
      return paints
    }
    const points = [0.04, 0.27, 0.5, 0.73, 0.96].flatMap((across) =>
      [0.2, 0.5, 0.8].map(
        (down) => new DOMPoint(left + across * (right - left), top + down * (bottom - top)),
      ),
    )
    const seen =
      work > MOST_WORK
        ? []
        : points.map((point) =>
            behind(point).reduceRight((below, paint) => over(paint, below), base),
          )
    // Without knowing what is behind, only a plate is sure to work.
    const look = readable(colors.get(key) ?? '', work > MOST_WORK ? null : seen)
    words.set(key, { ...look, dx, dy })
  }
  return words
}

function once<A, B>(read: (from: A) => B) {
  let known: B | undefined
  return (from: A) => (known ??= read(from))
}

function readShape(element: SVGGeometryElement) {
  let fade = 1
  for (
    let from: Element | null = element;
    from && from.tagName !== 'svg';
    from = from.parentElement
  )
    fade *= Number((from as SVGElement).style.opacity || 1)
  const paint = (name: 'fill' | 'stroke'): Color | null => {
    const hex = element.getAttribute(name)
    if (!hex || hex === 'none') return null
    const [r, g, b, a] = readColor(hex)
    return [r, g, b, a * fade]
  }
  return {
    inverse: 'isPointInFill' in element ? element.getScreenCTM()?.inverse() : undefined,
    fill: paint('fill'),
    line: paint('stroke'),
    /** A long path takes longer. */
    cost: 1 + (element.getAttribute('d')?.length ?? 0) / 100,
  }
}
