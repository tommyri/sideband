import { useState, type CSSProperties, type KeyboardEvent } from 'react'
import type { StatsSummary } from '../../lib/generated/StatsSummary'
import type { StatsTower } from '../../lib/generated/StatsTower'
import { litWindows, windowSize } from './skyline'
import {
  days,
  duration,
  least,
  nonStop,
  number,
  useDateWords,
  windowTime,
  type DateWords,
} from './words'

const isYear = (period: string) => period.length === 4

/** Where stars are on a sky 1104 pixels wide. The text has a clear sky. */
const stars = Array.from({ length: 26 }, (_, i) => ({
  left: ((i * 197 + 61) % 1064) + 20,
  top: ((i * 83 + 17) % 172) + 14,
  size: i % 3 ? 2 : 3,
  opacity: i % 2 ? 0.5 : 0.8,
})).filter((star) => star.left >= 400 || star.top <= 14)

function Sky() {
  return (
    <>
      {stars.map((star) => (
        <i
          key={star.left}
          className="stats-star"
          style={{
            left: `${(star.left / 1104) * 100}%`,
            top: star.top,
            width: star.size,
            height: star.size,
            opacity: star.opacity,
          }}
        />
      ))}
      <i className="stats-moon" />
    </>
  )
}

function comparison(summary: StatsSummary, voice: boolean, period: string, words: DateWords) {
  if (isYear(period)) return voice ? nonStop(summary.friends) : null
  const now = voice ? summary.friends : summary.messages
  const before = voice ? summary.friendsBefore : summary.messagesBefore
  if (before === null) return null
  const [year = 0, month = 1] = period.split('-').map(Number)
  const name = words.month(`${month === 1 ? year - 1 : year}-${month === 1 ? 12 : month - 1}`)
  const difference = now - before
  if (Math.abs(difference) < (voice ? least : 1)) return `The same as ${name}`
  // A month that has just begun is always behind.
  if (difference < 0 && summary.current) return null
  const amount = Math.abs(difference)
  const word = difference > 0 ? 'more' : voice ? 'less' : 'fewer'
  return `${voice ? duration(amount) : number(amount)} ${word} than ${name}`
}

function Tower({ lit, columns, compact }: { lit: number; columns: number; compact: boolean }) {
  const pitch = compact ? 10 : 13
  const [width, height, gap] = [columns === 2 ? 4 : 6, compact ? 7 : 9, 3]
  const wide = columns * width + (columns + 1) * gap
  const tall = Math.ceil(lit / columns) * pitch + gap + 2
  return (
    <svg
      viewBox={`0 0 ${wide} ${tall}`}
      preserveAspectRatio="none"
      width={wide}
      height={tall}
      aria-hidden="true"
    >
      <path d={`M0 ${tall}V3a3 3 0 0 1 3-3h${wide - 6}a3 3 0 0 1 3 3v${tall - 3}z`} />
      {Array.from({ length: lit }, (_, i) => (
        <rect
          key={i}
          x={gap + (i % columns) * (width + gap)}
          y={tall - (Math.floor(i / columns) + 1) * pitch}
          width={width}
          height={height}
          rx={1}
        />
      ))}
    </svg>
  )
}

function Skyline({
  summary,
  period,
  voice,
  compact,
  unit,
}: {
  summary: StatsSummary
  period: string
  voice: boolean
  compact: boolean
  unit: number
}) {
  const words = useDateWords()
  const [chosen, setChosen] = useState<number | null>(null)
  const { towers } = summary
  const year = isYear(period)
  const columns = year ? 4 : 2
  const value = (tower: StatsTower) => {
    const amount = voice ? tower.friends : tower.messages
    return amount >= (voice ? least : 1) ? amount : 0
  }
  const name = (index: number) => {
    const date = `${period}-${index + 1}`
    return year ? words.monthYear(date) : words.weekday(date)
  }
  const details = (tower: StatsTower) => [
    voice
      ? `${duration(tower.friends)} with friends`
      : `${number(tower.messages)} ${tower.messages === 1 ? 'message' : 'messages'}`,
    ...(voice && tower.alone >= least ? [`${duration(tower.alone)} alone`] : []),
  ]
  const standing = towers.flatMap((tower, index) => (value(tower) ? [index] : []))
  const tallest = standing.reduce(
    (best, index) => (value(towers[index]!) > value(towers[best]!) ? index : best),
    standing[0]!,
  )
  function move(event: KeyboardEvent<HTMLElement>, index: number) {
    const at = standing.indexOf(index)
    const next = {
      ArrowLeft: at - 1,
      ArrowRight: at + 1,
      Home: 0,
      End: standing.length - 1,
    }[event.key]
    if (next === undefined || event.metaKey || event.ctrlKey || event.altKey) return
    // The arrows step through months elsewhere on the screen.
    event.preventDefault()
    event.stopPropagation()
    const target = standing[Math.max(0, Math.min(standing.length - 1, next))]!
    event.currentTarget
      .closest('.stats-skyline')
      ?.querySelector<HTMLElement>(`[data-tower="${target}"]`)
      ?.focus()
  }
  const title = voice ? 'Time with friends' : 'Messages'
  return (
    <>
      <div
        className="stats-skyline"
        role="group"
        aria-label={`${title}, by ${year ? 'month' : 'day'}`}
        style={{ '--towers': towers.length } as CSSProperties}
        data-chosen={chosen !== null || undefined}
      >
        {towers.map((tower, index) => {
          const amount = value(tower)
          const label = year ? words.shortMonth(`${period}-${index + 1}`) : index + 1
          return (
            <div key={index}>
              {amount > 0 && (
                <span
                  className="stats-tower"
                  data-tower={index}
                  role="img"
                  aria-label={[name(index), ...details(tower)].join(', ')}
                  tabIndex={index === (chosen ?? tallest) ? 0 : -1}
                  data-active={chosen === index || undefined}
                  onPointerEnter={() => setChosen(index)}
                  onPointerLeave={() => setChosen(null)}
                  onFocus={() => setChosen(index)}
                  onBlur={() => setChosen(null)}
                  onKeyDown={(event) => move(event, index)}
                >
                  {voice && index === tallest && <b>{duration(amount)}</b>}
                  <Tower lit={litWindows(amount, unit)} columns={columns} compact={compact} />
                  {chosen === index && (
                    <span
                      className="stats-tip"
                      data-side={index >= towers.length / 3 ? 'left' : 'right'}
                    >
                      <strong>{name(index)}</strong>
                      {details(tower).map((line) => (
                        <span key={line}>{line}</span>
                      ))}
                    </span>
                  )}
                </span>
              )}
              {(year || index % 7 === 0) && <small aria-hidden="true">{label}</small>}
            </div>
          )
        })}
      </div>
      <table className="sr-only">
        <caption>{title}</caption>
        <tbody>
          {standing.map((index) => (
            <tr key={index}>
              <th scope="row">{name(index)}</th>
              <td>{details(towers[index]!).join(', ')}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </>
  )
}

/** The panel at the top: the big number and one tower for each day or month. */
export function NightSky({
  summary,
  period,
  voiceFrom,
  compact,
}: {
  summary: StatsSummary
  period: string
  voiceFrom: string | null
  compact: boolean
}) {
  const words = useDateWords()
  const voice = summary.friends >= least
  const most = Math.max(...summary.towers.map((t) => (voice ? t.friends : t.messages)))
  const unit = windowSize(most, isYear(period) ? 4 : 2, voice)
  const size = voice ? windowTime(unit) : `${number(unit)} ${unit === 1 ? 'message' : 'messages'}`
  const early = !voice && !!voiceFrom && period <= voiceFrom.slice(0, period.length)
  const compared = comparison(summary, voice, period, words)
  return (
    <section className="stats-night" aria-label={voice ? 'Time with friends' : 'Messages'}>
      <Sky />
      <div className="stats-night-head">
        <h2>{voice ? 'Time with friends' : 'Messages'}</h2>
        <strong>{voice ? duration(summary.friends) : number(summary.messages)}</strong>
        {compared && <p>{compared}</p>}
        <p>On {days(voice ? summary.days : summary.messageDays)}</p>
      </div>
      <div className="stats-night-key">
        {voice && summary.alone >= least && (
          <p>{duration(summary.alone)} alone in a room isn’t counted</p>
        )}
        {early && <p>Voice is counted from {words.full(voiceFrom)}</p>}
        <p className="stats-key">One lit window is {size}</p>
      </div>
      <Skyline
        key={period}
        summary={summary}
        period={period}
        voice={voice}
        compact={compact}
        unit={unit}
      />
    </section>
  )
}

/** Before there is anything to show. */
export function DarkNight({ back }: { back: () => void }) {
  return (
    <section className="stats-night stats-dark">
      <Sky />
      <h2>The lights are still out</h2>
      <p>Join a voice room or write a message, and your stats show up here.</p>
      <button className="button primary" onClick={back}>
        Back to your servers
      </button>
    </section>
  )
}
