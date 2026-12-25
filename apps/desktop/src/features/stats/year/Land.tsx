import { useMemo } from 'react'
import type { Stage } from '../review/geometry'
import { crownsOf, falling, landscape, passed, seasons, stars, treesOf } from './landscape'
import { order, type Scene } from './story'
import { train, type Shape } from './train'

export function Shapes({ list, late = 0 }: { list: Shape[]; late?: number }) {
  return list.map(({ d, fill, opacity, light }, i) => (
    <path
      key={i}
      d={d}
      fill={fill}
      opacity={opacity}
      className={light === undefined ? undefined : 'review-light'}
      style={light === undefined ? undefined : { animationDelay: `${200 + late + light * 70}ms` }}
    />
  ))
}

const slide = (x: number) => ({ transform: `translateX(${x}px)` })
const starry: Partial<Record<Scene, number>> = { days: 14, night: 40, shares: 40, you: 40, end: 40 }

const rockets = [
  { x: 0.66, y: 0.2, size: 74, color: '#ffb46b' },
  { x: 0.82, y: 0.13, size: 100, color: '#ff9ec4' },
  { x: 0.94, y: 0.3, size: 66, color: '#8fd0ff' },
]
const rings = [
  [0.45, 10],
  [0.75, 14],
  [1, 18],
] as const

/** New Year. They go up behind the mountains. */
function Fireworks({ width, base, compact }: Stage) {
  return rockets.map((rocket, i) => {
    const [x, y] = [width * rocket.x, base * rocket.y + 30]
    const size = rocket.size * (compact ? 0.6 : 1)
    return (
      <g
        key={rocket.color}
        className="review-burst"
        style={{ transformOrigin: `${x}px ${y}px`, animationDelay: `${300 + i * 260}ms` }}
      >
        {rings.flatMap(([ring, dots]) =>
          Array.from({ length: dots }, (_, dot) => {
            const angle = (2 * Math.PI * (dot + ring)) / dots
            return (
              <circle
                key={`${ring}-${dot}`}
                cx={x + size * ring * Math.cos(angle)}
                cy={y + size * ring * Math.sin(angle)}
                r={((5 - 2 * ring) * (compact ? 0.8 : 1.1)) / 2}
                fill={rocket.color}
                opacity={1.1 - ring * 0.5}
              />
            )
          }),
        )}
      </g>
    )
  })
}

/** Mountains, hills and trees go by behind the scenes. The season paints them. */
export function Land({ stage, scene }: { stage: Stage; scene: Scene }) {
  const { width, height, base, compact } = stage
  const art = useMemo(() => {
    const size = { width, height, base, compact, left: 0 }
    return {
      ...landscape(size),
      flakes: falling(size, 60),
      leaves: falling(size, 36),
      stars: stars(size),
    }
  }, [width, height, base, compact])
  const [, , , far, hill, snow] = seasons[scene]
  const { far: mountains, hills } = passed(stage, scene)
  const crowns = crownsOf(scene)
  const autumn = scene === 'chat' || scene === 'emoji'
  const round = autumn || scene === 'talk'
  return (
    <svg className="review-city" width={width} height={height} aria-hidden="true">
      {art.stars.map(({ index, x, y }) => (
        <circle
          key={index}
          cx={x}
          cy={y}
          r={index % 3 ? 1 : 1.5}
          fill="#fff"
          opacity={index < (starry[scene] ?? 0) ? (index % 2 ? 0.3 : 0.55) : 0}
        />
      ))}
      {scene === 'end' && <Fireworks {...stage} />}
      <g style={slide(mountains)}>
        <path d={art.mountains} fill={far} />
        {/* The month names stand in front of the mountains there. */}
        <path d={art.snow} fill={snow ?? '#d5dcf1'} opacity={snow && scene !== 'time' ? 0.75 : 0} />
      </g>
      <g style={slide(hills)}>
        <path d={art.hills} fill={hill} />
        <path d={art.firs} fill={treesOf(hill)} opacity={round ? 0 : 1} />
        <path d={art.trunks} fill="#38242f" opacity={round ? 1 : 0} />
        {art.crowns.map((d, i) => (
          <path key={i} d={d} fill={crowns[i]} opacity={round ? 1 : 0} />
        ))}
      </g>
      {art.flakes.map(({ index, x, y }) => (
        <circle
          key={index}
          cx={x}
          cy={y}
          r={(3 + (index % 3)) / 2}
          fill={scene === 'people' ? '#f6b9cb' : '#fff'}
          opacity={
            snow && !(scene === 'time' && y > base * 0.6 && y < base * 0.8)
              ? index % 2
                ? 0.7
                : 0.4
              : 0
          }
        />
      ))}
      {art.leaves.map(({ index, x, y }) => (
        <path
          key={index}
          d={`M${x} ${y}l7 ${4 - (index % 9)}`}
          stroke={['#f0a04b', '#d9603f', '#f3c667'][index % 3]}
          strokeWidth={4}
          strokeLinecap="round"
          opacity={autumn ? 0.8 : 0}
        />
      ))}
    </svg>
  )
}

/** Scenes with a train or a carriage of their own, or a bridge. */
const own: Scene[] = ['cover', 'time', 'people', 'night', 'shares']

/** The small train gets further with every scene. */
export function SmallTrain({ stage, scene }: { stage: Stage; scene: Scene }) {
  const { width, height, base, compact } = stage
  const h = compact ? 26 : 36
  const shapes = useMemo(
    () => train(0, base, h, { count: 3, wide: h * 2, gap: 3, windows: 4 }),
    [base, h],
  )
  const at = order.indexOf(scene) / (order.length - 1)
  const front = (width - (compact ? 330 : 420)) * at + (compact ? 180 : 250)
  return (
    <svg className="review-city" width={width} height={height} aria-hidden="true">
      <g style={slide(front)} opacity={own.includes(scene) ? 0 : 1}>
        <Shapes list={shapes} />
      </g>
    </svg>
  )
}
