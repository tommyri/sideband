import { useMemo, useState } from 'react'
import { ArrowRight } from 'lucide-react'
import type { StatsYear } from '../../../lib/generated/StatsYear'
import type { OpenReview } from '../../../store/app-store'
import { useOpenable } from '../openable'
import { ReviewShell, Unread } from '../review/ReviewShell'
import { InShort } from '../review/scenes'
import { skyStyle } from '../review/sky'
import { leaveReview } from '../review/stage'
import { round } from '../review/story'
import { Emoji } from '../StatsSections'
import { useDateWords, windowTime } from '../words'
import { Land, SmallTrain } from './Land'
import { seasons } from './landscape'
import { PictureScreen } from './PictureScreen'
import { Picture } from './scenes'
import { scenesOf, tell, thenOf, unitOf, type Scene, type YearReview } from './story'
import './year.css'

/** What stands beside the buttons. */
function Note({ scene, review }: { scene: Scene; review: YearReview }) {
  const words = useDateWords()
  const { summary, night } = review
  switch (scene) {
    case 'cover':
      return <p>Left and Right to move, Escape to leave</p>
    case 'time':
      return <p data-window>One lit window is {windowTime(unitOf(review))}</p>
    case 'people':
      return <p>{thenOf(review)}</p>
    case 'night':
      return (
        night && (
          <div className="year-clock">
            <p>
              <strong>{words.time(night.from)}</strong>
              <span>First hello</span>
            </p>
            <ArrowRight size={18} aria-hidden="true" />
            <p>
              <strong>{words.time(night.until)}</strong>
              <span>Last goodbye</span>
            </p>
          </div>
        )
      )
    case 'talk':
      return (
        <p className="year-key">
          <span>You</span>
          <span>Everyone you heard, {round(summary.heard)}</span>
        </p>
      )
    case 'end':
      return summary.current && <p>Still counting. The last days are added by New Year.</p>
    default:
      return null
  }
}

/** The year as one train ride through the seasons, one scene at a time. */
export function YearScreen({ open, year }: { open: OpenReview; year: StatsYear }) {
  const { profile, half } = open
  const review = useMemo(() => ({ ...open.review, year }), [open.review, year])
  const words = useDateWords()
  const scenes = useMemo(() => scenesOf(review), [review])
  const [at, setAt] = useState(0)
  const [making, setMaking] = useState<boolean | null>(null)
  const loved = useOpenable(review.summary.loved, profile.id)
  const scene = scenes[at] ?? 'cover'
  const said = tell(scene, review, words, half)
  if (making)
    return <PictureScreen review={review} profile={profile} back={() => setMaking(false)} />

  return (
    <ReviewShell
      label="Year in review"
      scenes={scenes}
      at={at}
      go={setAt}
      name={(name) => tell(name, review, words).kicker}
      style={(stage) => {
        const [top, middle, low] = seasons[scene]
        return skyStyle([top, middle, low], stage.base / stage.height)
      }}
      behind={(stage) => <Land stage={stage} scene={scene} />}
      front={(stage) => <SmallTrain stage={stage} scene={scene} />}
      note={<Note scene={scene} review={review} />}
    >
      {(stage) => (
        <div className="year" data-scene={scene} data-long={said.headline.length > 26}>
          <Picture scene={scene} stage={stage} review={review} profile={profile} loved={loved} />
          <div className="review-text">
            <p>{said.kicker}</p>
            <h1>
              {scene === 'emoji' && review.summary.emoji[0] && (
                <>
                  <Emoji emoji={review.summary.emoji[0]} />{' '}
                </>
              )}
              {said.headline}
            </h1>
            {said.lines.map((line) => line && <p key={line}>{line}</p>)}
            {scene === 'cover' && review.missed && <Unread />}
            {scene === 'end' && (
              <>
                <InShort review={review} />
                <div className="review-after">
                  {/* Back from the picture, it has the focus again. */}
                  <button
                    className="button"
                    autoFocus={making === false}
                    onClick={() => setMaking(true)}
                  >
                    Make a picture
                  </button>
                  <button className="button" onClick={() => leaveReview(true)}>
                    Open your stats
                  </button>
                  <button className="button" onClick={() => setAt(0)}>
                    Watch again
                  </button>
                </div>
              </>
            )}
          </div>
        </div>
      )}
    </ReviewShell>
  )
}
