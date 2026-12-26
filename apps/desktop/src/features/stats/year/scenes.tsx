import type { ComponentType, CSSProperties } from 'react'
import { AtSign, Hash } from 'lucide-react'
import type { StatsMessage } from '../../../lib/generated/StatsMessage'
import type { OpenReview } from '../../../store/app-store'
import { navigateMessage } from '../../chat/navigation'
import { messageLink } from '../../chat/rich-model'
import { at, type Stage } from '../review/geometry'
import { Art, Face, Own } from '../review/scenes'
import { LIT } from '../review/sky'
import { hoursOf, round, traits } from '../review/story'
import { litWindows } from '../skyline'
import { Avatar, Emoji } from '../StatsSections'
import { duration, least, nameOf, number, reactions, replies, useDateWords } from '../words'
import { Shapes } from './Land'
import {
  biggestDay,
  monthOf,
  mostMonth,
  PANES,
  ticketFacts,
  unitOf,
  type Scene,
  type YearReview,
} from './story'
import {
  carriage,
  circle,
  engine,
  outline,
  rect,
  ROOF,
  STRIPE,
  topOf,
  train,
  TRAIN,
  wheels,
} from './train'

export type SceneProps = Pick<OpenReview, 'profile'> & {
  review: YearReview
  stage: Stage
  /** The most loved message, when the member can still open it. */
  loved: StatsMessage | null
}

const NEON = '#83dcc0'
const wait = (ms: number): CSSProperties => ({ animationDelay: `${200 + ms}ms` })
const months = Array.from({ length: 12 }, (_, month) => month)

/** The train waits at the first station. */
function Cover({ stage, review }: SceneProps) {
  const words = useDateWords()
  const { width, base, compact } = stage
  const [h, wide] = compact ? [74, 150] : [122, 250]
  const posts = (compact ? [0.55, 0.9] : [0.5, 0.86]).map((share) => width * share)
  const [signWide, signHigh] = compact ? [128, 40] : [210, 62]
  const middle = (posts[0]! + posts[1]!) / 2
  const [x, y] = [middle - signWide / 2, base - h * 1.9]
  const shapes = train(width - (compact ? 190 : 330), base, h, {
    count: Math.ceil(width / wide),
    wide,
    gap: 6,
    windows: 5,
  })
  return (
    <Art stage={stage}>
      {posts.map((post) => (
        <g key={post}>
          <path d={rect(post - 2, base - 2 * h, 4, 2 * h)} fill={ROOF} />
          <circle cx={post} cy={base - 2 * h} r={h * 0.45} fill={LIT} opacity={0.16} />
          <circle cx={post} cy={base - 2 * h} r={h * 0.1} fill={LIT} />
        </g>
      ))}
      {[0.12, 0.88].map((leg) => (
        <path
          key={leg}
          d={rect(x + signWide * leg - 2, y + signHigh, 4, base - y - signHigh)}
          fill={ROOF}
        />
      ))}
      <rect
        x={x + 1}
        y={y + 1}
        width={signWide - 2}
        height={signHigh - 2}
        rx={5}
        fill="#16204a"
        stroke="#fff"
        strokeOpacity={0.9}
        strokeWidth={2}
      />
      <text
        x={middle}
        y={y + signHigh / 2}
        dy="0.36em"
        textAnchor="middle"
        fontSize={compact ? 22 : 34}
        fontWeight={700}
      >
        {words.month(review.firstMonth)}
      </text>
      <Shapes list={shapes} />
    </Art>
  )
}

/** One carriage for each month. */
function Time({ stage, review }: SceneProps) {
  const words = useDateWords()
  const { width, left, base, compact } = stage
  const [gap, h, wheel] = compact ? [3, 104, 12] : [6, 176, 18]
  const wide = (width - 2 * left - 11 * gap) / 12
  const hours = hoursOf(review)
  const unit = unitOf(review)
  const most = mostMonth(review)
  const top = topOf(base, h, wheel)
  const label = hours.map(
    ({ month, time }) => `${words.month(month)} ${time ? round(time) : '0 min'}`,
  )
  return (
    <Art stage={stage} label={label.join(', ')}>
      {hours.map(({ month, time }, i) => {
        const x = width - left - (hours.length - i) * (wide + gap) + gap
        const middle = x + wide / 2
        const lit = litWindows(time, unit)
        return (
          <g key={month}>
            <Shapes list={carriage(x, base, wide, h, { ...PANES, lit, wheel })} late={i * 60} />
            <text x={middle} y={top - 9} textAnchor="middle" fontSize={14}>
              {words.shortMonth(month)}
            </text>
            {i === (most ?? -1) - (12 - hours.length) && (
              <>
                <rect x={middle - 28} y={top - 54} width={56} height={26} rx={13} fill={LIT} />
                <text
                  x={middle}
                  y={top - 41}
                  dy="0.36em"
                  textAnchor="middle"
                  fontSize={14}
                  className="year-print"
                >
                  {round(time)}
                </text>
              </>
            )}
          </g>
        )
      })}
    </Art>
  )
}

/** Who was there most, month by month, in the windows of one carriage. */
function People({ stage, review }: SceneProps) {
  const words = useDateWords()
  const { width, left, base, compact } = stage
  const [cell, gap, wheel, roof] = compact ? [60, 10, 22, 10] : [106, 16, 36, 16]
  const wide = 6 * cell + 7 * gap
  const tall = cell + (compact ? 20 : 26)
  const high = 2 * tall + 3 * gap + (compact ? 26 : 44)
  const [x, y] = [width - left - wide, base - high - wheel * 0.55]
  return (
    <>
      <Art stage={stage}>
        <Shapes
          list={[
            ...wheels(
              [0.07, 0.16, 0.84, 0.93].map((share) => x + wide * share),
              base,
              wheel,
            ),
            { d: rect(x, y, wide, high, 14), fill: TRAIN },
            { d: rect(x + 10, y - roof, wide - 20, compact ? 14 : 22, 8), fill: ROOF },
            {
              d: rect(x, y + high - (compact ? 16 : 26), wide, compact ? 3 : 5),
              fill: STRIPE,
            },
          ]}
        />
      </Art>
      <ul className="year-people" style={at(x, y)}>
        {review.year.people.map((member, i) => (
          <li
            key={i}
            data-dark={!member}
            aria-hidden={!member}
            {...(member && {
              title: nameOf(member),
              'aria-label': `${words.month(monthOf(review, i))}: ${nameOf(member)}`,
            })}
            style={{
              ...at(
                gap + (i % 6) * (cell + gap),
                gap + (compact ? 4 : 8) + Math.floor(i / 6) * (tall + gap),
                cell,
                tall,
              ),
              ...wait(i * 70),
            }}
          >
            {member && (
              <Face size={cell * 0.68}>
                <Avatar member={member} />
              </Face>
            )}
            <span>{words.shortMonth(monthOf(review, i))}</span>
          </li>
        ))}
      </ul>
    </>
  )
}

const DAY = 24 * 60 * 60_000
const HOUR = 60 * 60_000
/** A day with this much time or more has the largest star. */
const BRIGHT = 5 * HOUR

/** The year as a band of stars. Every star is a day with friends. */
function Days({ stage, review }: SceneProps) {
  const words = useDateWords()
  const { width, left, base, compact } = stage
  const year = Number(review.period)
  const { days } = review.year
  const { streak } = review.summary
  const [from, to] = [left + 6, width - left - 6]
  const [row, bend] = compact ? [15, 18] : [24, 46]
  const top = base - (compact ? 272 : 360)
  const step = (to - from) / 52
  const offset = (new Date(year, 0, 1).getDay() + 6) % 7
  const place = (day: number) => {
    const [week, weekday] = [Math.floor((day + offset) / 7), (day + offset) % 7]
    const down = Math.sin((week / 52) * Math.PI * 1.6 + 0.5) * bend
    return [from + week * step, top + weekday * row - down] as const
  }
  const dayOf = (month: number, day: number) =>
    Math.round((Date.UTC(year, month, day) - Date.UTC(year, 0, 1)) / DAY)
  const indexOf = (text: string) => {
    const [, month = 1, day = 1] = text.split('-').map(Number)
    return dayOf(month - 1, day)
  }
  const run = streak
    ? { first: indexOf(streak.day), last: indexOf(streak.lastDay ?? streak.day) }
    : { first: 0, last: -1 }
  const inRun = (day: number) => day >= run.first && day <= run.last
  const biggest = biggestDay(review.year)
  const [x, y] = place(biggest.index)
  const date = new Date(year, 0, 1 + biggest.index)
  const dateText = `${year}-${date.getMonth() + 1}-${date.getDate()}`
  // The words stay on the stage and out of each other's way.
  const flip = x < left + 240
  const wordsAt = flip ? x - 6 : x + 40
  const middle = Math.min(
    to - 70,
    Math.max(from + 60, (place(run.first)[0] + place(run.last)[0]) / 2),
  )
  const near = flip ? middle > x - 80 && middle < x + 280 : middle > x - 280 && middle < x + 110
  const names = top + 7 * row + (compact ? 28 : 47)
  return (
    <Art stage={stage} label={`${number(review.summary.days)} days with friends`}>
      <path
        d={days
          .flatMap((_, day) =>
            // A new week starts at the top again.
            inRun(day) && inRun(day + 1) && (day + 1 + offset) % 7
              ? [`M${place(day).join(' ')}L${place(day + 1).join(' ')}`]
              : [],
          )
          .join('')}
        stroke={NEON}
        strokeWidth={1.5}
        opacity={0.55}
      />
      {days.map((time, day) => {
        const [cx, cy] = place(day)
        if (!time) return <circle key={day} cx={cx} cy={cy} r={1} fill="#fff" opacity={0.16} />
        const much = Math.min(1, time / BRIGHT)
        return (
          <circle
            key={day}
            className="review-light"
            style={wait(day * 3)}
            cx={cx}
            cy={cy}
            r={((3 + 3 * much) * (compact ? 0.8 : 1.25)) / 2}
            fill={inRun(day) ? NEON : '#fff3d6'}
            fillOpacity={inRun(day) ? 1 : 0.65 + 0.35 * much}
          />
        )
      })}
      {months.map((month) => (
        <text
          key={month}
          x={place(dayOf(month, 8))[0]}
          y={names}
          textAnchor="middle"
          fontSize={12}
          className="year-soft"
        >
          {words.shortMonth(monthOf(review, month))}
        </text>
      ))}
      <path
        d={`M${x} ${top - (compact ? 14 : 36)}V${y - (compact ? 10 : 16)}`}
        stroke="#fff"
        strokeWidth={1.5}
        opacity={0.5}
      />
      <circle cx={x} cy={y} r={compact ? 15 : 22} fill={LIT} opacity={0.22} />
      <circle cx={x} cy={y} r={compact ? 6 : 8.5} fill={LIT} />
      <g textAnchor={flip ? 'start' : 'end'}>
        <text x={wordsAt} y={top - (compact ? 41 : 69)} fontSize={14}>
          {words.weekday(dateText)}
        </text>
        <text x={wordsAt} y={top - (compact ? 21 : 48)} fontSize={13} className="year-soft">
          Your biggest day, {duration(biggest.time)}
        </text>
      </g>
      {!!streak && streak.amount > 2 && (
        <text
          x={middle}
          y={near ? names + 22 : top - (compact ? 23 : 60)}
          textAnchor="middle"
          fontSize={13}
          className="year-run"
        >
          {number(streak.amount)} days in a row
        </text>
      )}
    </Art>
  )
}

/** The train crosses the valley from the first hello to the last goodbye. */
function Night({ stage, review, profile }: SceneProps) {
  const { width, left, base, compact } = stage
  const [size, deck, thick] = compact ? [90, base - 106, 12] : [170, base - 170, 18]
  const moon = { x: width * 0.8, y: compact ? 120 : 190 }
  const [h, wide, pillar] = compact ? [58, 82, 10] : [92, 132, 18]
  const count = Math.max(9, Math.round((width - 2 * left) / 122))
  const span = (width - 2 * left) / count
  const front = width - left - h * 2.3
  const people = [...(review.night?.people ?? []), null]
  const seats = people.map((member, i) => ({ member, x: front - (i + 1) * (wide + 5) }))
  const face = h * 0.62
  const top = topOf(deck, h) + h * 0.17
  const stone = '#0f1734'
  const arch = (x: number) =>
    outline([
      [x, deck + 10],
      [x + span, deck + 10],
      [x + span, deck + span * 0.42],
      [x + span * 0.86, deck + span * 0.26],
      [x + span / 2, deck + span * 0.18],
      [x + span * 0.14, deck + span * 0.26],
      [x, deck + span * 0.42],
    ])
  const ends = Array.from({ length: count + 1 }, (_, i) => left + i * span)
  return (
    <>
      <Art stage={stage}>
        <circle cx={moon.x} cy={moon.y} r={size * 0.75} fill="#ffe3b3" opacity={0.12} />
        <circle cx={moon.x} cy={moon.y} r={size / 2} fill="#ffe3b3" />
        <path
          fill={stone}
          d={
            rect(0, deck, width, thick) +
            ends.map((x) => rect(x - pillar / 2, deck, pillar, base - deck)).join('') +
            ends.slice(0, -1).map(arch).join('')
          }
        />
        <path d={rect(0, deck, width, 2)} fill="#7f8bb8" />
        <g className="year-ride">
          <Shapes
            list={[
              ...engine(front, deck, h),
              ...seats.flatMap(({ x }) => carriage(x, deck, wide, h)),
              {
                d: seats
                  .map(({ x }) => rect(x + (wide - face * 1.5) / 2, top, face * 1.5, face, 5))
                  .join(''),
                fill: LIT,
              },
            ]}
          />
        </g>
      </Art>
      {seats.map(({ member, x }, i) => (
        <Face
          key={i}
          size={face * 0.88}
          style={{
            ...at(x + (wide - face * 0.88) / 2, top + face * 0.06),
            position: 'absolute',
            ...wait(500 + i * 120),
          }}
        >
          {member ? <Avatar member={member} /> : <Own profile={profile} />}
        </Face>
      ))}
    </>
  )
}

const stops = [
  [0.152, 0.21],
  [0.152, 0.47],
  [0.264, 0.67],
  [0.264, 0.87],
] as const

/** The rooms as stations on one line. */
function Rooms({ stage, review }: SceneProps) {
  const { width, left, base, compact } = stage
  const [wide, high] = compact ? [400, 268] : [590, 420]
  const [x, y] = [width - left - wide, base - high - (compact ? 44 : 90)]
  const { rooms } = review.year
  const stations = rooms.map((room, i) => {
    const [right, down] = stops[i]!
    const size = i ? (compact ? 22 : 32) - i * 2 : compact ? 52 : 84
    return { room, x: right * wide, y: down * high, size, first: !i }
  })
  return (
    <>
      <Art stage={stage}>
        {[0.12, 0.88].map((leg) => (
          <path
            key={leg}
            d={rect(x + wide * leg - 4, y + high, 8, base - y - high)}
            fill="#0b1c2a"
          />
        ))}
      </Art>
      <div className="year-map" style={at(x, y, wide, high)}>
        <svg width={wide} height={high} aria-hidden="true">
          <path
            d={`M${stations.map((stop) => `${stop.x} ${stop.y}`).join('L')}`}
            fill="none"
            stroke={NEON}
            strokeWidth={compact ? 8 : 12}
            strokeLinejoin="round"
          />
          {stations.map((stop, i) => (
            <g key={i} className="review-light" style={wait(i * 180)}>
              {stop.first && (
                <circle cx={stop.x} cy={stop.y} r={stop.size * 0.75} fill={NEON} opacity={0.16} />
              )}
              <circle cx={stop.x} cy={stop.y} r={stop.size / 2} fill={NEON} />
              <circle
                cx={stop.x}
                cy={stop.y}
                r={(stop.size - (stop.first ? (compact ? 12 : 18) : 8)) / 2}
                fill="#f2f5f6"
              />
            </g>
          ))}
        </svg>
        <ol>
          {stations.map(({ room, first, ...stop }, i) => (
            <li
              key={i}
              data-first={first}
              style={{
                top: stop.y - (compact ? 22 : 24),
                left: stop.x + (first ? (compact ? 42 : 66) : compact ? 24 : 36),
                ...wait(i * 180),
              }}
            >
              <div>
                <strong>{room.name}</strong>
                <span>{room.server}</span>
              </div>
              <strong>{round(room.time)}</strong>
            </li>
          ))}
        </ol>
      </div>
    </>
  )
}

/** Two ridges: everyone's voices behind, the member's own in front. */
function Talk({ stage, review }: SceneProps) {
  const words = useDateWords()
  const { width, left, base, compact } = stage
  const from = width * (compact ? 0.36 : 0.4)
  const to = width - left
  const step = (to - from) / 12
  const floor = base - (compact ? 52 : 70)
  const { talk } = review.year
  const all = talk.map(({ own, heard }) => own + heard)
  const scale = (compact ? 260 : 430) / Math.max(1, ...all)
  const ridge = (sums: number[]) => {
    const points: [number, number][] = [
      [from - step * 0.8, base],
      [from - step * 0.3, floor],
    ]
    for (const [i, sum] of sums.entries()) {
      points.push([from + (i + 0.5) * step, floor - sum * scale])
      const low = Math.min(sum, sums[i + 1] ?? 0) * 0.45
      points.push([from + (i + 1) * step, floor - low * scale])
    }
    points[points.length - 1] = [to + step * 0.3, floor]
    return outline([...points, [Math.min(width, to + step * 0.8), base]])
  }
  const label = talk.map(
    ({ own, heard }, i) =>
      `${words.month(monthOf(review, i))} you ${own ? duration(own) : '0 min'}, others ${heard ? duration(heard) : '0 min'}`,
  )
  return (
    <Art stage={stage} label={label.join('. ')}>
      <path className="review-light" d={ridge(all)} fill="#4a2f5e" />
      <path
        className="review-light"
        style={wait(300)}
        d={ridge(talk.map(({ own }) => own))}
        fill="#ffb27a"
      />
      {months.map((month) => (
        <text
          key={month}
          x={from + (month + 0.5) * step}
          y={floor + 17}
          textAnchor="middle"
          fontSize={12}
          className="year-print"
        >
          {words.shortMonth(monthOf(review, month))}
        </text>
      ))}
    </Art>
  )
}

const tilts = [-2.5, 2, -1.5]

/** Three postcards. */
function Chat({ stage, review, loved }: SceneProps) {
  const words = useDateWords()
  const { width, left, base, compact } = stage
  const { fan, replyBuddy } = review.summary
  const [wide, high, gap] = compact ? [304, 92, 12] : [430, 142, 30]
  const cards = [
    loved && {
      title: 'Most loved message',
      name: `${loved.name} · ${words.day(loved.at)}`,
      icon: loved.direct ? AtSign : Hash,
      text: reactions(loved.reactions),
      message: loved,
      member: null,
    },
    fan && {
      title: 'Biggest fan',
      name: nameOf(fan.member),
      text: `${reactions(fan.amount)} to you`,
      icon: null,
      member: fan.member,
    },
    replyBuddy && {
      title: 'Reply buddy',
      name: nameOf(replyBuddy.member),
      text: `${replies(replyBuddy.amount)} between you`,
      icon: null,
      member: replyBuddy.member,
    },
  ].filter((card) => !!card)
  return (
    <ul className="year-cards">
      {cards.map((card, i) => (
        <li
          key={card.title}
          style={{
            ...at(
              width - left - wide - (compact ? [8, 44, 14] : [30, 130, 50])[i]!,
              base - (compact ? 336 : 608) + i * (high + gap),
              wide,
              high,
            ),
            rotate: `${tilts[i]}deg`,
            ...wait(i * 180),
          }}
        >
          <div>
            <span>{card.title}</span>
            <strong>
              {card.icon && <card.icon size={18} />}
              <span>{card.name}</span>
            </strong>
            <span>{card.text}</span>
          </div>
          {card.member ? (
            <span className="year-stamp">
              <Face size={compact ? 40 : 64}>
                <Avatar member={card.member} />
              </Face>
            </span>
          ) : (
            <button
              className="button"
              aria-label="Open the most loved message"
              onClick={() =>
                navigateMessage(
                  messageLink(card.message.server, card.message.channel, card.message.id),
                )
              }
            >
              Open
            </button>
          )}
        </li>
      ))}
    </ul>
  )
}

const stickers = [
  { x: 0.35, y: 0.5, size: 0.74, color: '#fff1d9', turn: -6 },
  { x: 0.66, y: 0.31, size: 0.46, color: '#ffd9c2', turn: 5 },
  { x: 0.62, y: 0.77, size: 0.38, color: '#cfe9ff', turn: -4 },
  { x: 0.81, y: 0.64, size: 0.28, color: '#e3d5ff', turn: 8 },
]
/** Stickers on a suitcase. A bigger sticker was used more. */
function Suitcase({ stage, review }: SceneProps) {
  const { width, left, base, compact } = stage
  const [wide, high, corner, hold] = compact ? [370, 236, 20, 26] : [590, 392, 30, 42]
  const [x, y] = [width - left - wide - (compact ? 0 : 20), base - high - (compact ? 22 : 32)]
  const grip = wide * 0.26
  const line = compact ? 7 : 11
  const k = compact ? 34 : 54
  // A quarter of a circle in each corner.
  const corners = [
    `M0 0h${k}a${k} ${k} 0 0 1 ${-k} ${k}z`,
    `M${wide} 0v${k}a${k} ${k} 0 0 1 ${-k} ${-k}z`,
    `M0 ${high}v${-k}a${k} ${k} 0 0 1 ${k} ${k}z`,
    `M${wide} ${high}h${-k}a${k} ${k} 0 0 1 ${k} ${-k}z`,
  ]
  return (
    <>
      <Art stage={stage}>
        <rect
          x={x + (wide - grip) / 2 + line / 2}
          y={y - hold + 8 + line / 2}
          width={grip - line}
          height={hold + 10}
          rx={12 - line / 2}
          fill="none"
          stroke="#3b2330"
          strokeWidth={line}
        />
      </Art>
      <div className="year-case" style={{ ...at(x, y, wide, high), borderRadius: corner }}>
        <svg width={wide} height={high} aria-hidden="true">
          <path
            fill="#5f2f2c"
            d={
              [0.1, 0.87].map((share) => rect(wide * share, 0, wide * 0.035, high)).join('') +
              corners.join('')
            }
          />
        </svg>
        <ul>
          {review.summary.emoji.slice(0, stickers.length).map((emoji, i) => {
            const { color, turn, ...place } = stickers[i]!
            const size = place.size * high
            return (
              <li
                key={`${emoji.server} ${emoji.text}`}
                aria-label={`${emoji.text}, ${number(emoji.count)}`}
                style={{
                  ...at(place.x * wide - size / 2, place.y * high - size / 2, size, size),
                  background: color,
                  borderWidth: compact ? 3 : 5,
                  rotate: `${turn}deg`,
                  fontSize: size * 0.44,
                  paddingTop: size * 0.09 - (compact ? 3 : 5),
                  ...wait(i * 180),
                }}
              >
                <Emoji emoji={emoji} />
                <span style={{ fontSize: size < 80 ? 12 : size < 200 ? 14 : 19, top: size * 0.66 }}>
                  {number(emoji.count)}
                </span>
              </li>
            )
          })}
        </ul>
      </div>
    </>
  )
}

const SEATS = 11
/** The cinema carriage. */
function Cinema({ stage, review, profile }: SceneProps) {
  const { width, left, base, compact } = stage
  const { favourite, watched, shared, mostViewers } = review.summary
  const [wide, high, wheel, roof, pad] = compact ? [400, 268, 24, 12, 14] : [690, 440, 40, 18, 24]
  const [x, y] = [width - left - wide, base - high - wheel * 0.55]
  const inside = { wide: wide - 2 * pad, high: high - pad - (compact ? 26 : 44) }
  const screen = { wide: inside.wide * 0.62, high: inside.high * 0.68 }
  const [screenX, screenY] = [x + (wide - screen.wide) / 2, y + pad + inside.high * 0.07]
  const floor = y + pad + inside.high
  const viewers = Math.min(SEATS, Math.max(1, mostViewers))
  const show = watched >= least ? favourite : null
  return (
    <>
      <Art stage={stage}>
        <Shapes
          list={[
            { d: rect(x - 60, base - wheel * 1.4, 60, 6), fill: '#11142a' },
            ...wheels(
              [0.07, 0.16, 0.84, 0.93].map((share) => x + wide * share),
              base,
              wheel,
            ),
            { d: rect(x, y, wide, high, 16), fill: TRAIN },
            { d: rect(x + 12, y - roof, wide - 24, compact ? 18 : 26, 9), fill: ROOF },
            {
              d: rect(x, y + high - (compact ? 16 : 26), wide, compact ? 3 : 5),
              fill: STRIPE,
            },
            { d: rect(x + pad, y + pad, inside.wide, inside.high, 8), fill: '#171a34' },
            {
              d: rect(screenX - 14, screenY - 14, screen.wide + 28, screen.high + 28, 20),
              fill: '#cfe3ff',
              opacity: 0.1,
            },
          ]}
        />
        {Array.from({ length: SEATS }, (_, i) => {
          const r = (compact ? 15 : 26) + ((i * 7) % 4)
          const middle = x + pad + ((i + 0.5) * inside.wide) / SEATS
          const taken = Math.abs(i - (SEATS - 1) / 2) <= (viewers - 1) / 2 + 0.25
          return (
            <g key={i}>
              {taken && <path d={circle(middle, floor - r * 1.05, r / 2)} fill="#070a16" />}
              <path
                d={rect(middle - r * 0.85, floor - r * 0.62, r * 1.7, r * 0.62, r * 0.3)}
                fill="#8f3540"
              />
              <path d={rect(middle - r * 0.85, floor - r * 0.3, r * 1.7, r * 0.3)} fill="#8f3540" />
            </g>
          )
        })}
      </Art>
      <div
        className="year-screen"
        style={{
          ...at(screenX, screenY, screen.wide, screen.high),
          paddingTop: screen.high * 0.1,
        }}
      >
        <Face size={compact ? 56 : 112}>
          {show ? <Avatar member={show.member} /> : <Own profile={profile} />}
        </Face>
        <strong>{show ? `You watched ${nameOf(show.member)} most` : 'Your screen'}</strong>
        <span>{round(show ? show.amount : shared)}</span>
      </div>
    </>
  )
}

/** The member's own ticket. */
function You({ stage, review, profile }: SceneProps) {
  const words = useDateWords()
  const { width, left, base, compact } = stage
  const [wide, high] = compact ? [430, 206] : [640, 300]
  const [first] = review.traits
  return (
    <div
      className="year-ticket"
      style={at(
        width - left - wide - (compact ? 4 : 16),
        base - high - (compact ? 52 : 104),
        wide,
        high,
      )}
    >
      <div>
        <div className="year-passenger">
          <Face size={compact ? 54 : 84}>
            <Own profile={profile} />
          </Face>
          <p>
            <span>Passenger</span>
            <strong>{profile.name}</strong>
          </p>
        </div>
        <strong className="year-trait">{first && traits[first.kind].name}</strong>
        <dl>
          {ticketFacts(review, words).map(([name, value]) => (
            <div key={name}>
              <dt>{name}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
      </div>
      <p className="year-stub" aria-label={review.period}>
        {review.period.slice(0, 2)}
        <br />
        {review.period.slice(2)}
      </p>
    </div>
  )
}

const pictures: Partial<Record<Scene, ComponentType<SceneProps>>> = {
  cover: Cover,
  time: Time,
  people: People,
  days: Days,
  night: Night,
  rooms: Rooms,
  talk: Talk,
  chat: Chat,
  emoji: Suitcase,
  shares: Cinema,
  you: You,
}
/** What a scene shows beside its text. */
export function Picture({ scene, ...props }: SceneProps & { scene: Scene }) {
  const Art = pictures[scene]
  return Art && <Art {...props} />
}
