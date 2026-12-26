import { useMemo, useState } from 'react'
import type { OpenReview } from '../../../store/app-store'
import { openProblemReport } from '../../diagnostics/api'
import { useOpenable } from '../openable'
import { Emoji } from '../StatsSections'
import { useDateWords, windowTime } from '../words'
import { YearScreen } from '../year/YearScreen'
import { City } from './City'
import { ReviewShell, Unread } from './ReviewShell'
import { InShort, Picture } from './scenes'
import { skies, skyStyle } from './sky'
import { leaveReview } from './stage'
import { scenesOf, tell, unitOf } from './story'

export function ReviewScreen({ open }: { open: OpenReview }) {
  const { year } = open.review
  return year ? <YearScreen open={open} year={year} /> : <HalfYear open={open} />
}

/** January to June as one night over the city, one scene at a time. */
function HalfYear({ open }: { open: OpenReview }) {
  const { review, profile } = open
  const words = useDateWords()
  const scenes = useMemo(() => scenesOf(review), [review])
  const [at, setAt] = useState(0)
  const loved = useOpenable(review.summary.loved, profile.id)
  const scene = scenes[at] ?? 'cover'
  const said = tell(scene, review, words)
  const note =
    scene === 'cover'
      ? 'Left and Right to move, Escape to leave'
      : scene === 'time'
        ? `One lit window is ${windowTime(unitOf(review))}`
        : scene === 'week' && 'Brighter windows, more time with friends'

  return (
    <ReviewShell
      label="Half-year review"
      scenes={scenes}
      at={at}
      go={setAt}
      name={(name) => tell(name, review, words).kicker}
      style={(stage) => skyStyle(skies[scene], stage.base / stage.height)}
      behind={(stage) => <City stage={stage} scene={scene} />}
      note={
        <>
          {note && <p data-window={scene !== 'cover'}>{note}</p>}
          {scene === 'end' && (
            <div>
              <p>Numbers that look wrong? This is a first try before the year in review.</p>
              <button onClick={openProblemReport}>Report a problem</button>
            </div>
          )}
        </>
      }
    >
      {(stage) => (
        <>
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
          <Picture scene={scene} stage={stage} review={review} profile={profile} loved={loved} />
        </>
      )}
    </ReviewShell>
  )
}
