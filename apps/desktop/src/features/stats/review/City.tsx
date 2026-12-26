import { useMemo } from 'react'
import { arcOf, pane, towerSize, wall, type Stage } from './geometry'
import { LIT, TOWER, mix, order, type Scene } from './sky'

const heights = [3, 7, 5, 9, 4, 10, 6, 3, 8, 5, 11, 4, 7, 9, 3, 6, 10, 5, 8, 4, 6, 11, 3]
/** How much of the city is lit. It grows towards midnight. */
const lights = [0.05, 0.12, 0.17, 0.22, 0.27, 0.32, 0.37]
const lit = (at: number) => (at >= 9 ? 0 : 1 + Math.min(at, 5))

function skyline({ width, base, compact }: Stage) {
  let walls = ''
  const windows = lights.map(() => '')
  for (let x = -6, i = 0; x < width; i++) {
    const columns = 3 + ((i * 5) % 4)
    const rows = Math.round(heights[i % heights.length]! * (compact ? 0.66 : 1))
    const { wide, tall } = towerSize({ columns, rows })
    walls += wall(x, base, wide, tall)
    for (let k = 0; k < columns * rows; k++) {
      const from = lights.findIndex((share) => ((k * 37 + i * 53) % 100) / 100 < share)
      if (from >= 0) windows[from] += pane(x, base, k, { columns, rows })
    }
    x += wide + 3 + ((i * 11) % 9)
  }
  return { walls, windows }
}

function starry({ width, base, compact }: Stage) {
  return Array.from({ length: 52 }, (_, i) => ({
    x: ((i * 197 + 61) % (width - 40)) + 20,
    y: ((i * 83 + 17) % Math.floor(base * 0.6)) + 60,
    size: i % 3 ? 2 : 3,
    light: i % 2 ? 0.35 : 0.6,
    index: i,
    // The text has a clear sky.
  })).filter((star) => star.x >= (compact ? 420 : 560) || star.y >= (compact ? 220 : 380))
}

/** It waits behind the city before the second scene and after the last night. */
function moonOf(stage: Stage, scene: Scene) {
  const { width, base, compact } = stage
  if (scene === 'night') {
    const arc = arcOf(stage)
    return { x: arc.middle, y: arc.ground - arc.high, r: arc.moon }
  }
  const at = order.indexOf(scene)
  const t = at / 10
  const r = compact ? 20 : 28
  const down = at === 0 || at === 10
  return {
    x: width * (0.6 + 0.33 * t) + r,
    y: down ? base + r : base * (0.3 - 0.2 * Math.sin(Math.PI * t)) + 26 + r,
    r,
  }
}

/** The sky and the skyline behind every scene. They stay while scenes change. */
export function City({ stage, scene }: { stage: Stage; scene: Scene }) {
  const { width, height, base, compact } = stage
  const { walls, windows, stars } = useMemo(
    () => ({
      ...skyline({ width, height, base, compact, left: 0 }),
      stars: starry({ width, height, base, compact, left: 0 }),
    }),
    [width, height, base, compact],
  )
  const at = order.indexOf(scene)
  const night = 1 - Math.abs(at - 5) / 5
  const shown = Math.round(12 + 40 * night)
  const moon = moonOf(stage, scene)
  const [setting, rising] = compact ? [190, 150] : [300, 240]
  return (
    <svg className="review-city" width={width} height={height} aria-hidden="true">
      {stars.map((star) => (
        <circle
          key={star.index}
          cx={star.x}
          cy={star.y}
          r={star.size / 2}
          fill="#fff"
          opacity={star.index < shown ? star.light * (0.4 + 0.6 * night) : 0}
        />
      ))}
      <circle
        cx={width * (compact ? 0.62 : 0.6) + setting / 2}
        cy={base - setting * 0.22}
        r={setting / 2}
        fill="#ffc58c"
        style={{ transform: `translateY(${at === 0 ? 0 : setting}px)` }}
      />
      <circle
        cx={width * 0.7 + rising / 2}
        cy={base - rising * 0.12}
        r={rising / 2}
        fill="#ffe2ae"
        style={{ transform: `translateY(${at === 10 ? 0 : rising}px)` }}
      />
      <g style={{ transform: `translate(${moon.x}px, ${moon.y}px) scale(${moon.r})` }}>
        <circle r={1.5} fill="#ffd9a0" opacity={scene === 'night' ? 0.12 : 0} />
        <circle r={1} fill="#ffd9a0" />
      </g>
      <path d={walls} className="review-walls" />
      {windows.map((path, level) => (
        <path
          key={level}
          d={path}
          fill={mix(LIT, TOWER, 0.66)}
          opacity={level <= lit(at) ? 1 : 0}
        />
      ))}
    </svg>
  )
}
