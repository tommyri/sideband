import { useEffect, useEffectEvent, useRef, type CSSProperties, type ReactNode } from 'react'
import { ArrowLeft, X } from 'lucide-react'
import type { Stage } from './geometry'
import { leaveReview, useStage } from './stage'
import '../../home/home.css'
import './review.css'

type On = (stage: Stage) => ReactNode

/** What both reviews share: one scene at a time on a stage, and the way
 * through them. */
export function ReviewShell<Scene extends string>({
  label,
  scenes,
  at,
  go,
  name,
  style,
  behind,
  front,
  note,
  children,
}: {
  label: string
  scenes: Scene[]
  at: number
  go: (to: number) => void
  /** What the way through calls a scene. */
  name: (scene: Scene) => string
  style: (stage: Stage) => CSSProperties
  /** The art that stays while scenes change, behind and in front of them. */
  behind: On
  front?: On
  /** Beside the buttons. */
  note: ReactNode
  children: On
}) {
  const [screen, { stage, scale }] = useStage()
  const main = useRef<HTMLButtonElement>(null)
  const last = at === scenes.length - 1
  const move = (by: number) => go(Math.min(scenes.length - 1, Math.max(0, at + by)))
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey) return
    if (event.shiftKey || document.querySelector('dialog[open], [role="menu"]')) return
    const control =
      event.target instanceof Element && event.target.closest('button, a, input, textarea, select')
    if (event.key === 'Escape') leaveReview()
    else if (event.key === 'ArrowLeft') move(-1)
    else if (event.key === 'ArrowRight') move(1)
    // On a button, Space presses it.
    else if (event.key === ' ' && !control) move(1)
    else return
    event.preventDefault()
  })
  useEffect(() => {
    const listener = (event: KeyboardEvent) => onKey(event)
    window.addEventListener('keydown', listener)
    return () => window.removeEventListener('keydown', listener)
  }, [])
  useEffect(() => {
    // Also when the button with the focus is not on this scene.
    const { activeElement } = document
    if (!activeElement || !screen.current?.contains(activeElement))
      main.current?.focus({ preventScroll: true })
  }, [at, screen])

  return (
    <main
      className="server-directory review"
      ref={screen}
      aria-label={label}
      data-size={stage.compact ? 'compact' : 'desktop'}
      style={style(stage)}
    >
      <div
        className="review-stage"
        style={{
          width: stage.width,
          height: stage.height,
          transform: scale === 1 ? undefined : `scale(${scale})`,
        }}
      >
        {behind(stage)}
        <div aria-live="polite">
          <div className="review-scene" key={scenes[at]}>
            {children(stage)}
          </div>
        </div>
        {front?.(stage)}
        <footer className="review-street" style={{ top: stage.base }}>
          {note}
          {at > 0 && (
            <button
              className="button review-back"
              aria-label="Back"
              title="Back"
              onClick={() => move(-1)}
            >
              <ArrowLeft size={18} />
            </button>
          )}
          <button
            className="button primary"
            ref={main}
            onClick={() => (last ? leaveReview() : move(1))}
          >
            {last ? 'Done' : at ? 'Next' : 'Start'}
          </button>
        </footer>
        <nav className="review-bars" aria-label="Scenes">
          {scenes.map((scene, i) => (
            <button
              key={scene}
              aria-label={`${i + 1} of ${scenes.length}: ${name(scene)}`}
              aria-current={i === at ? 'step' : undefined}
              data-past={i <= at}
              onClick={() => go(i)}
            />
          ))}
        </nav>
        <button
          className="review-close"
          aria-label="Close"
          title="Close"
          onClick={() => leaveReview()}
        >
          <X size={20} />
        </button>
      </div>
    </main>
  )
}

export const Unread = () => (
  <p className="review-warning">Some of your stats couldn’t be read, so numbers may be too low.</p>
)
