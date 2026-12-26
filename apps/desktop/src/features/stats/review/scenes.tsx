import type { ComponentType, CSSProperties, ReactNode } from 'react'
import { AtSign, Hash } from 'lucide-react'
import type { StatsMessage } from '../../../lib/generated/StatsMessage'
import type { OpenReview } from '../../../store/app-store'
import { navigateMessage } from '../../chat/navigation'
import { messageLink } from '../../chat/rich-model'
import { ProfileImage } from '../../profile/ProfileImage'
import { litWindows } from '../skyline'
import { Avatar, Emoji } from '../StatsSections'
import { duration, least, nameOf, number, reactions, replies, useDateWords } from '../words'
import { arcOf, at, pane, towerSize, wall, type Stage, type Windows } from './geometry'
import { LIT, TOWER } from './sky'
import { hoursOf, round, unitOf, type Scene } from './story'

export type SceneProps = OpenReview & {
  stage: Stage
  /** The most loved message, when the member can still open it. */
  loved: StatsMessage | null
}

export const Art = ({
  stage,
  label,
  children,
}: {
  stage: Stage
  label?: string
  children: ReactNode
}) => (
  <svg
    className="review-art"
    width={stage.width}
    height={stage.height}
    {...(label ? { role: 'img', 'aria-label': label } : { 'aria-hidden': true })}
  >
    {children}
  </svg>
)

export function Face({
  size,
  style,
  children,
}: {
  size: number
  style?: CSSProperties
  children: ReactNode
}) {
  return (
    <span
      className="review-face"
      style={{ ...style, width: size, height: size, fontSize: size * 0.42 }}
    >
      {children}
    </span>
  )
}
export const Own = ({ profile }: Pick<OpenReview, 'profile'>) => (
  <ProfileImage name={profile.name} photo={profile.photo} />
)

function Time(props: SceneProps) {
  const words = useDateWords()
  const { stage } = props
  const { compact, width, left, base } = stage
  const [paneWidth, paneHeight, gap, pitch] = compact ? [8, 11, 4, 15] : [13, 20, 6, 26]
  const slot = compact ? 68 : 108
  const hours = hoursOf(props.review)
  const unit = unitOf(props.review)
  const towers = hours.map(({ month, time }, i) => {
    const lit = litWindows(time, unit)
    const windows: Windows = {
      columns: 4,
      rows: Math.max(1, Math.ceil(lit / 4)),
      width: paneWidth,
      height: paneHeight,
      gap,
      pitch,
    }
    const { wide, tall } = towerSize(windows)
    const x = width - left - (hours.length - i) * slot + (slot - wide) / 2
    return { month, windows, lit, wide, tall, x }
  })
  const label = hours.map(
    ({ month, time }) => `${words.month(month)} ${time ? duration(time) : '0 min'}`,
  )
  return (
    <>
      <Art stage={stage} label={label.join(', ')}>
        {towers.map(({ month, windows, lit, wide, tall, x }, i) => (
          <g key={month}>
            <path d={wall(x, base, wide, tall)} fill={TOWER} />
            {Array.from({ length: Math.ceil(lit / 4) }, (_, row) => (
              <path
                key={row}
                className="review-light"
                style={{ animationDelay: `${200 + i * 60 + row * 45}ms` }}
                d={Array.from({ length: Math.min(4, lit - row * 4) }, (_, k) =>
                  pane(x, base, row * 4 + k, windows),
                ).join('')}
                fill={LIT}
              />
            ))}
          </g>
        ))}
      </Art>
      {towers.map(({ month, wide, tall, x }) => (
        <b
          key={month}
          className="review-center"
          aria-hidden="true"
          style={at(x - 20, base - tall - 26, wide + 40)}
        >
          {words.shortMonth(month)}
        </b>
      ))}
    </>
  )
}

/** The house where the lights are on. The best friend has the big window. */
function People({ stage, review }: SceneProps) {
  const { compact, width, left, base } = stage
  const [cell, tall, gap] = compact ? [118, 118, 12] : [178, 208, 18]
  const [wide, high] = [3 * cell + 4 * gap, 2 * tall + 3 * gap + 6]
  const places = [
    [0, 0, 2],
    [2, 0, 1],
    [0, 1, 1],
    [1, 1, 1],
    [2, 1, 1],
  ] as const
  return (
    <ul className="review-house" style={at(width - left - wide, base - high, wide, high)}>
      {places.map(([column, row, span], i) => {
        const friend = review.summary.people[i]
        const big = span === 2
        const size = big ? (compact ? 64 : 116) : compact ? 48 : 88
        return (
          <li
            key={i}
            data-big={big}
            data-dark={!friend}
            aria-hidden={!friend}
            style={{
              ...at(
                gap + column * (cell + gap),
                gap + row * (tall + gap),
                span * cell + (span - 1) * gap,
                tall,
              ),
              animationDelay: `${200 + i * 140}ms`,
            }}
          >
            {friend && (
              <>
                <Face size={size}>
                  <Avatar member={friend.member} />
                </Face>
                <div>
                  <strong>{nameOf(friend.member)}</strong>
                  <span>{duration(friend.together)}</span>
                </div>
              </>
            )}
          </li>
        )
      })}
    </ul>
  )
}

const weekdays = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
const glow = [0.07, 0.3, 0.52, 0.76, 1]

function Week({ stage, review }: SceneProps) {
  const words = useDateWords()
  const { week } = review.summary
  const { compact, width, left, base } = stage
  const [paneWidth, paneHeight, gap] = compact ? [13, 26, 5] : [18, 40, 7]
  const names = compact ? 34 : 44
  const wide = names + 24 * (paneWidth + gap) + gap
  const tall = 7 * (paneHeight + gap) + gap + 26
  const [x, y] = [width - left - wide, base - tall]
  const column = (hour: number) => x + names + gap + hour * (paneWidth + gap)
  const most = Math.max(...week.flat())
  return (
    <div aria-hidden="true">
      <Art stage={stage}>
        <path d={wall(x, base, wide, tall, 6)} fill={TOWER} />
        {week.map((hours, day) =>
          hours.map((amount, hour) => {
            const step = amount ? Math.ceil((amount / most) * 4) : 0
            return (
              <rect
                key={`${day}-${hour}`}
                className={step ? 'review-light' : undefined}
                style={{ animationDelay: `${200 + hour * 25}ms` }}
                x={column(hour)}
                y={y + gap + day * (paneHeight + gap)}
                width={paneWidth}
                height={paneHeight}
                rx={2}
                fill={step ? LIT : '#fff'}
                fillOpacity={glow[step]}
              />
            )
          }),
        )}
      </Art>
      {weekdays.map((name, day) => (
        <small
          key={name}
          style={at(
            x + (compact ? 10 : 14),
            y + gap + day * (paneHeight + gap) + paneHeight / 2 - 9,
          )}
        >
          {name}
        </small>
      ))}
      {[0, 6, 12, 18].map((hour) => (
        <small key={hour} style={at(column(hour), base - 25)}>
          {words.time(((hour + 6) % 24) * 60)}
        </small>
      ))}
    </div>
  )
}

/** The moon goes from the first hello to the last goodbye. */
function Night({ stage, review }: SceneProps) {
  const words = useDateWords()
  const { left, right, middle, ground, high, moon } = arcOf(stage)
  const radius = (right - left) / 2
  const ends = [
    [left, review.night?.from ?? 0, 'First hello'],
    [right, review.night?.until ?? 0, 'Last goodbye'],
  ] as const
  return (
    <>
      <Art stage={stage}>
        {Array.from({ length: 41 }, (_, i) => {
          const angle = Math.PI * (1 - i / 40)
          // The moon is in front of these.
          if (high * (1 - Math.sin(angle)) + radius * Math.abs(Math.cos(angle)) < moon) return null
          return (
            <circle
              key={i}
              className="review-light"
              style={{ animationDelay: `${200 + i * 25}ms` }}
              cx={middle + radius * Math.cos(angle)}
              cy={ground - high * Math.sin(angle)}
              r={i % 5 ? 1.5 : 3.5}
              fill="#fff"
              fillOpacity={i % 5 ? 0.4 : 0.9}
            />
          )
        })}
      </Art>
      {ends.map(([x, minutes, what]) => (
        <p key={what} className="review-end" style={at(x - 56, ground + 12, 112)}>
          <strong>{words.time(minutes)}</strong>
          <span>{what}</span>
        </p>
      ))}
    </>
  )
}

function Room({ stage, review }: SceneProps) {
  const { compact, width, left, base } = stage
  const name = review.summary.home?.name ?? ''
  const [wide, high] = compact ? [330, 112] : [540, 176]
  const x = width - left - wide - (compact ? 10 : 20)
  const windows: Windows = {
    columns: compact ? 22 : 36,
    rows: compact ? 7 : 14,
    width: 7,
    gap: 4,
  }
  const body = towerSize(windows)
  const from = x + (wide - body.wide) / 2
  const top = base - body.tall
  const lit = Array.from({ length: windows.columns * windows.rows }, (_, k) => k)
  // A long name gets smaller letters.
  const size = Math.max(20, Math.min(compact ? 40 : 62, (wide - 40) / (0.6 * [...name].length)))
  return (
    <>
      <Art stage={stage}>
        <path d={wall(from, base, body.wide, body.tall)} fill={TOWER} />
        <path
          className="review-light"
          style={{ animationDelay: '200ms' }}
          d={lit
            .filter((k) => (k * 29) % 100 < 24)
            .map((k) => pane(from, base, k, windows))
            .join('')}
          fill={LIT}
        />
        {[0.2, 0.8].map((share) => (
          <rect key={share} x={x + wide * share} y={top - 22} width={6} height={24} fill={TOWER} />
        ))}
      </Art>
      <strong
        className="review-sign"
        aria-hidden="true"
        style={{ ...at(x, top - 20 - high, wide, high), fontSize: size }}
      >
        <span>{name}</span>
      </strong>
    </>
  )
}

function Chat({ stage, review, loved }: SceneProps) {
  const words = useDateWords()
  const { fan, replyBuddy } = review.summary
  const { compact, width, left, base } = stage
  const wide = compact ? 344 : 460
  const pairs = [
    fan && { title: 'Biggest fan', ...fan, text: `with ${reactions(fan.amount)} to you` },
    replyBuddy && {
      title: 'Reply buddy',
      ...replyBuddy,
      text: `${replies(replyBuddy.amount)} between you`,
    },
  ]
  const cards: [string, ReactNode][] = []
  if (loved)
    cards.push([
      'Most loved message',
      <>
        <div>
          <span>Most loved message</span>
          <strong>
            {loved.direct ? <AtSign size={16} /> : <Hash size={16} />}
            <span>{loved.name}</span>
            <span>
              · {compact ? words.shortDay(loved.at) : words.day(loved.at)} ·{' '}
              {reactions(loved.reactions)}
            </span>
          </strong>
        </div>
        <button
          className="button"
          aria-label="Open the most loved message"
          onClick={() => navigateMessage(messageLink(loved.server, loved.channel, loved.id))}
        >
          Open
        </button>
      </>,
    ])
  for (const pair of pairs)
    if (pair)
      cards.push([
        pair.title,
        <>
          <Face size={compact ? 40 : 52}>
            <Avatar member={pair.member} />
          </Face>
          <div>
            <span>{pair.title}</span>
            <strong>
              <span>
                {nameOf(pair.member)}, {pair.text}
              </span>
            </strong>
          </div>
        </>,
      ])
  return (
    <ul className="review-chat" style={at(width - left - wide, base - (compact ? 302 : 516), wide)}>
      {cards.map(([title, content], i) => (
        <li key={title} style={{ animationDelay: `${200 + i * 180}ms` }}>
          {content}
        </li>
      ))}
    </ul>
  )
}

// Where each firework is, the most used first.
const bursts = [
  { x: 330, y: 220, color: '#ffb46b' },
  { x: 90, y: 320, color: '#ffe08a' },
  { x: 560, y: 350, color: '#8fd0ff' },
  { x: 90, y: 120, color: '#ff9ec4' },
]
const DOTS = 14

/** Fireworks. The size follows how often each was used. */
function Fireworks({ stage, review }: SceneProps) {
  const { compact, width, base } = stage
  const { emoji } = review.summary
  const most = emoji[0]?.count ?? 1
  const x = width - (compact ? 396 : 656)
  const y = base - (compact ? 338 : 622)
  const shown = emoji.slice(0, bursts.length).map((item, i) => {
    const { color, ...place } = bursts[i]!
    const size = i ? Math.min(90, 54 + 96 * (item.count / most) ** 2) : 150
    return {
      item,
      color,
      x: x + place.x * (compact ? 0.58 : 1),
      y: y + place.y * (compact ? 0.52 : 1),
      size: size * (compact ? 0.6 : 1),
    }
  })
  return (
    <>
      <Art stage={stage}>
        {shown.map(({ item, color, x, y, size }, i) => (
          <g
            key={item.text}
            className="review-burst"
            style={{ transformOrigin: `${x}px ${y}px`, animationDelay: `${200 + i * 220}ms` }}
          >
            {[0.82, 1.06].flatMap((ring, outer) =>
              Array.from({ length: DOTS }, (_, dot) => {
                const angle = (2 * Math.PI * (dot + outer / 2)) / DOTS
                // The count stands below.
                if (Math.abs(angle - Math.PI / 2) < 0.6) return null
                return (
                  <circle
                    key={`${outer}-${dot}`}
                    cx={x + size * ring * Math.cos(angle)}
                    cy={y + size * ring * Math.sin(angle)}
                    r={((outer ? 3 : 5) * (compact ? 0.7 : 1)) / 2}
                    fill={color}
                    fillOpacity={outer ? 0.6 : 0.95}
                  />
                )
              }),
            )}
          </g>
        ))}
      </Art>
      <ul className="review-emoji">
        {shown.map(({ item, x, y, size }, i) => (
          <li
            key={`${item.server} ${item.text}`}
            aria-label={`${item.text}, ${number(item.count)}`}
            style={{
              ...at(x - size, y - size * 0.64, size * 2),
              fontSize: size,
              animationDelay: `${200 + i * 220}ms`,
            }}
          >
            <Emoji emoji={item} />
            <b style={{ top: size * 1.26 }}>{number(item.count)}</b>
          </li>
        ))}
      </ul>
    </>
  )
}

function Screen({ stage, review, profile }: SceneProps) {
  const { compact, width, left, base } = stage
  const { favourite, watched, shared, mostViewers } = review.summary
  const [wide, high] = compact ? [360, 210] : [600, 350]
  const x = width - left - wide
  const y = base - high - (compact ? 72 : 130)
  const viewers = Math.min(mostViewers, 16)
  const slot = wide / Math.max(11, viewers)
  const size = compact ? 76 : 128
  const show = watched >= least ? favourite : null
  return (
    <>
      <Art stage={stage}>
        {[0.14, 0.86].map((share) => (
          <rect
            key={share}
            x={x + wide * share - 5}
            y={y + high}
            width={10}
            height={base - y - high}
            fill={TOWER}
          />
        ))}
        {Array.from({ length: viewers }, (_, i) => {
          const r = (compact ? 18 : 28) + ((i * 7) % 5)
          const middle = x + wide / 2 + (i + 0.5 - viewers / 2) * slot
          return (
            <g key={i} fill="#070a16">
              <circle cx={middle} cy={base - r} r={r / 2} />
              <path d={wall(middle - r, base + r * 0.05, 2 * r, r * 0.6, r * 0.5)} />
            </g>
          )
        })}
      </Art>
      <div className="review-screen" style={at(x, y, wide, high)}>
        <Face size={size} style={{ marginTop: high * 0.18 - 8 }}>
          {show ? <Avatar member={show.member} /> : <Own profile={profile} />}
        </Face>
        <strong>{show ? `You watched ${nameOf(show.member)} most` : 'Your screen'}</strong>
        <span>{duration(show ? show.amount : shared)}</span>
      </div>
    </>
  )
}

/** One window left. It is always the member's own, whatever they are. */
function You({ stage, profile }: SceneProps) {
  const { compact, width, left, base } = stage
  const windows = compact
    ? { columns: 13, rows: 15, width: 9, height: 13, gap: 5, pitch: 18 }
    : { columns: 15, rows: 19, width: 14, height: 18, gap: 7, pitch: 25 }
  const { columns, rows, gap, pitch } = windows
  const { wide, tall } = towerSize(windows)
  const x = width - left - wide - (compact ? 30 : 90)
  // Theirs takes the place of 7 by 6 small ones, or 7 by 5.
  const high = compact ? 5 : 6
  const side = (columns - 7) / 2
  const dark = Array.from({ length: columns * rows }, (_, k) => k).filter((k) => {
    const [row, column] = [Math.floor(k / columns), k % columns]
    return column < side || column >= side + 7 || row < rows - 2 - high || row >= rows - 2
  })
  const own = {
    left: x + gap + side * (windows.width + gap),
    top: base - (rows - 2) * pitch,
    width: 7 * windows.width + 6 * gap,
    height: high * pitch - (pitch - windows.height),
  }
  return (
    <>
      <Art stage={stage}>
        <path d={wall(x, base, wide, tall)} fill={TOWER} />
        <path
          d={dark.map((k) => pane(x, base, k, windows)).join('')}
          fill="#fff"
          fillOpacity={0.06}
        />
      </Art>
      <div className="review-own" style={own}>
        <Face size={Math.min(own.width, own.height) * 0.72}>
          <Own profile={profile} />
        </Face>
      </div>
    </>
  )
}

const pictures: Partial<Record<Scene, ComponentType<SceneProps>>> = {
  time: Time,
  people: People,
  week: Week,
  night: Night,
  room: Room,
  chat: Chat,
  emoji: Fireworks,
  shares: Screen,
  you: You,
}
/** What a scene shows beside its text. */
export function Picture({ scene, ...props }: SceneProps & { scene: Scene }) {
  const Art = pictures[scene]
  return Art && <Art {...props} />
}

/** Everything in short, on the last scene. */
export function InShort({ review }: Pick<OpenReview, 'review'>) {
  const { summary } = review
  const [friend] = summary.people
  const [emoji] = summary.emoji
  const items: [string, ReactNode][] = [
    ['With friends', summary.friends >= least && round(summary.friends)],
    ['Most with', friend && nameOf(friend.member)],
    ['Longest night', summary.night && duration(summary.night.amount)],
    ['Home room', summary.home?.name],
    ['Messages', !!summary.messages && number(summary.messages)],
    [
      'Most used',
      emoji && (
        <>
          <Emoji emoji={emoji} /> {number(emoji.count)}
        </>
      ),
    ],
  ]
  return (
    <dl className="review-short">
      {items.map(
        ([name, value]) =>
          value && (
            <div key={name}>
              <dt>{name}</dt>
              <dd>{value}</dd>
            </div>
          ),
      )}
    </dl>
  )
}
