import { useEffect, useState } from 'react'
import { useDeadline, type PostingWait } from './usePostingStatus'
import './posting.css'

function WaitSeconds({ until }: { until: number }) {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const timer = window.setTimeout(
      () => setNow(Date.now()),
      Math.max(1, (until - now) % 1000 || 1000),
    )
    return () => window.clearTimeout(timer)
  }, [now, until])
  const seconds = Math.max(1, Math.ceil((until - now) / 1000))
  return (
    <span aria-live="off">
      {seconds} {seconds === 1 ? 'second' : 'seconds'}
    </span>
  )
}

export function PostingNotice({ timeoutUntil, reason, slowUntil }: PostingWait) {
  const end = useDeadline(timeoutUntil)
  const blocked = !!(timeoutUntil || slowUntil)
  const [hadRestriction, setHadRestriction] = useState(blocked)
  if (blocked && !hadRestriction) setHadRestriction(true)

  // Keep the live region mounted between states, including on initial load.
  // Only the countdown changes every second and it opts out of live updates.
  const style = timeoutUntil
    ? 'posting-notice text-timeout'
    : slowUntil
      ? 'posting-notice'
      : 'sr-only'
  return (
    <div role="status" className={style}>
      {timeoutUntil ? (
        <>
          <strong>You’re timed out until {end}</strong>
          {reason && <p>{reason}</p>}
        </>
      ) : slowUntil ? (
        <strong>
          Slow mode · You can send again in <WaitSeconds key={slowUntil} until={slowUntil} />
        </strong>
      ) : hadRestriction ? (
        'You can send messages again.'
      ) : null}
    </div>
  )
}
