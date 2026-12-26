import { useEffect, useState } from 'react'
import type { LocalProfile } from '../../../lib/generated/LocalProfile'
import type { StatsReview } from '../../../lib/generated/StatsReview'
import { useAppStore, type OpenReview } from '../../../store/app-store'
import { localProfiles } from '../../profile/managementApi'
import { statsReview, statsReviewSeen } from '../api'
import { useDateWords } from '../words'
import { Shapes } from '../year/Land'
import { scenesOf as yearScenesOf, spanOf as yearSpanOf } from '../year/story'
import { outline, train } from '../year/train'
import { pane, towerSize, wall } from './geometry'
import { LIT } from './sky'
import { scenesOf, spanOf } from './story'
import './review-row.css'

/** Each is as high as the row, so that ones that don't fit wrap out of it. */
function Skyline() {
  return (
    <div className="review-skyline" aria-hidden="true">
      {Array.from({ length: 24 }, (_, i) => {
        const windows = { columns: 3 + (i % 3), rows: 1 + ((i * 7 + i * i) % 4) }
        const { wide, tall } = towerSize(windows)
        const lit = Array.from({ length: windows.columns * windows.rows }, (_, k) => k)
        return (
          <span key={i} style={{ marginRight: 4 + ((i * 5) % 7) }}>
            <svg width={wide} height={tall}>
              <path d={wall(0, tall, wide, tall)} fill="#40264a" />
              <path
                d={lit
                  .filter((k) => (k * 7 + i) % 3 === 0)
                  .map((k) => pane(0, tall, k, windows))
                  .join('')}
                fill={LIT}
              />
            </svg>
          </span>
        )
      })}
    </div>
  )
}

const flakes = Array.from({ length: 24 }, (_, i) => ({
  x: 40 + ((i * 197 + 31) % 420),
  y: 10 + ((i * i * 23 + i * 17) % 52),
}))
type Rides = { high: number; front: number; count: number; peaks: [number, number][] }
const rides: Record<'desktop' | 'compact', Rides> = {
  desktop: {
    high: 96,
    front: 401,
    count: 5,
    peaks: [
      [0, 1],
      [80, 0.5],
      [150, 0.8],
      [240, 0.34],
      [330, 0.76],
      [410, 0.45],
      [510, 1],
    ],
  },
  compact: {
    high: 84,
    front: 119,
    count: 2,
    peaks: [
      [0, 1],
      [60, 0.55],
      [100, 0.75],
      [150, 0.42],
      [210, 1],
    ],
  },
}

/** The front of the train stays in sight. What doesn't fit is cut on the left. */
function Train({ size }: { size: 'desktop' | 'compact' }) {
  const { high, front, count, peaks } = rides[size]
  const h = (26 * high) / 96
  const wide = peaks.at(-1)![0]
  return (
    <div className="review-train" data-size={size} aria-hidden="true">
      <svg width={wide} height={high}>
        <path d={outline(peaks.map(([x, y]) => [x, y * high] as const))} fill="#4b5089" />
        {flakes
          .filter(({ x }) => x < wide)
          .map(({ x, y }) => (
            <circle key={x} cx={x} cy={y} r={1.5} fill="#fff" opacity={0.6} />
          ))}
        <Shapes list={train(front, high, h, { count, wide: h * 2, gap: 3, windows: 4 })} />
      </svg>
    </div>
  )
}

/** What the row says, by kind of review. */
function useText({ review }: OpenReview) {
  const words = useDateWords()
  if (!review.year) {
    const { title, range } = spanOf(review, words)
    return { title, text: `${range}, told as one night` }
  }
  const { title, range } = yearSpanOf(review, words)
  const whole = title === review.period
  return { title, text: `${whole ? 'The whole year' : range}, as one train ride` }
}

function ReviewRow({
  open,
  whose,
  later,
}: {
  open: OpenReview
  whose?: string
  later?: () => void
}) {
  const { profile, review, half } = open
  const { title, text } = useText(open)
  function watch() {
    void statsReviewSeen(profile.id, review.period).catch(() => {})
    useAppStore.getState().openReview(open)
  }
  return (
    <section
      className="review-row"
      data-year={!!review.year}
      aria-label={review.year ? 'Year in review' : 'Half-year review'}
    >
      {review.year ? (
        <>
          <Train size="desktop" />
          <Train size="compact" />
        </>
      ) : (
        <Skyline />
      )}
      <div>
        <strong>Your {title.replace('\n', ' ')}</strong>
        <span>
          {text}
          {whose && `, for ${whose}`}
        </span>
      </div>
      {later && (
        <button className="button" onClick={later}>
          Not now
        </button>
      )}
      {!later && half && (
        <button
          className="button"
          onClick={() => useAppStore.getState().openReview({ profile, review: half })}
        >
          First half
        </button>
      )}
      <button className="button primary" onClick={watch}>
        Watch
      </button>
    </section>
  )
}

const hasScenes = (review: StatsReview) =>
  (review.year ? yearScenesOf(review) : scenesOf(review)).length > 0

/** A review with enough to tell. Without a period, the one for Home. */
async function find(profile: LocalProfile, period: string | null): Promise<OpenReview | null> {
  const review = await statsReview(profile.id, period)
  if (!review || !hasScenes(review)) return null
  if (!review.year) return { profile, review }
  const half = await statsReview(profile.id, `${review.period}-H1`)
  return { profile, review, half: half && hasScenes(half) ? half : null }
}

/** On Home for a month, until the member has watched it or doesn't want to. */
export function ReviewOffer() {
  const [offers, setOffers] = useState<OpenReview[]>([])
  const [several, setSeveral] = useState(false)
  useEffect(() => {
    let live = true
    async function load() {
      const { profiles } = await localProfiles()
      const found = await Promise.all(
        profiles.map((profile) => find(profile, null).catch(() => null)),
      )
      if (!live) return
      setSeveral(profiles.length > 1)
      setOffers(found.filter((open) => !!open))
    }
    load().catch(() => {})
    return () => {
      live = false
    }
  }, [])
  const [first] = offers
  if (!first) return null
  return (
    <ReviewRow
      open={first}
      whose={several ? first.profile.name : undefined}
      later={() => {
        void statsReviewSeen(first.profile.id, first.review.period).catch(() => {})
        setOffers(offers.slice(1))
      }}
    />
  )
}

/** On its year in Your stats, for good. */
export function ReviewOfYear({ profile, year }: { profile: LocalProfile; year: string }) {
  const [open, setOpen] = useState<OpenReview | null>(null)
  useEffect(() => {
    let live = true
    async function load() {
      const found = (await find(profile, year)) ?? (await find(profile, `${year}-H1`))
      if (live) setOpen(found)
    }
    load().catch(() => {})
    return () => {
      live = false
    }
  }, [profile, year])
  return open && <ReviewRow open={open} />
}
