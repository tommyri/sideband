import { useEffect, useEffectEvent, useRef, useState } from 'react'
import { X } from 'lucide-react'
import type { LocalProfile } from '../../../lib/generated/LocalProfile'
import { fileData } from '../../chat/attachments'
import { saveStatsPicture } from '../api'
import { leaveReview, useStage } from '../review/stage'
import { describe, draw, pngOf, posterOf, SIDE, start, type Show } from './poster'
import type { YearReview } from './story'

const says = {
  ready: 'Made on this computer. Sideband doesn’t post it anywhere.',
  saved: 'Saved.',
  copied: 'Copied. Paste it in a chat.',
  notSaved: 'Couldn’t save the picture. Try another folder.',
  notCopied: 'Couldn’t copy the picture. Save it instead.',
}

/** A picture of the year to post. What is on it is the member's choice. */
export function PictureScreen({
  review,
  profile,
  back,
}: {
  review: YearReview
  profile: LocalProfile
  back: () => void
}) {
  const [screen, { stage, scale }] = useStage()
  const { compact } = stage
  const [show, setShow] = useState(start)
  const [state, setState] = useState<keyof typeof says>('ready')
  const [busy, setBusy] = useState(false)
  const canvas = useRef<HTMLCanvasElement>(null)
  const save = useRef<HTMLButtonElement>(null)
  const poster = posterOf(review, profile.name, show)

  const redraw = useEffectEvent((live: () => boolean) => {
    if (canvas.current) void draw(canvas.current, poster, show.me ? profile : null, live)
  })
  useEffect(() => {
    let live = true
    redraw(() => live)
    return () => {
      live = false
    }
  }, [show])
  useEffect(() => save.current?.focus({ preventScroll: true }), [])
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if (event.key !== 'Escape' || event.defaultPrevented) return
    if (document.querySelector('dialog[open], [role="menu"]')) return
    event.preventDefault()
    back()
  })
  useEffect(() => {
    const listener = (event: KeyboardEvent) => onKey(event)
    window.addEventListener('keydown', listener)
    return () => window.removeEventListener('keydown', listener)
  }, [])

  function choose(change: Partial<Show>) {
    setShow({ ...show, ...change })
    setState('ready')
  }
  async function savePicture() {
    if (!canvas.current || busy) return
    setBusy(true)
    try {
      const saved = await saveStatsPicture(await fileData(await pngOf(canvas.current)))
      setState(saved ? 'saved' : 'ready')
    } catch {
      setState('notSaved')
    } finally {
      setBusy(false)
    }
  }
  async function copyPicture() {
    if (!canvas.current) return
    try {
      // WebKit only allows this at once, so it gets the picture later.
      const item = new ClipboardItem({ 'image/png': pngOf(canvas.current) })
      await navigator.clipboard.write([item])
      setState('copied')
    } catch {
      setState('notCopied')
    }
  }

  const choices: [keyof Show, string, string?][] = [
    ['me', 'Your name and photo'],
    ['friends', 'Friends’ names', compact ? 'Ask first' : 'Ask them first'],
    ['rooms', 'Room names'],
  ]
  return (
    <main
      className="server-directory year-picture"
      ref={screen}
      aria-label="Make a picture"
      data-size={compact ? 'compact' : 'desktop'}
    >
      <div
        className="year-desk"
        style={{
          width: stage.width,
          height: stage.height,
          transform: scale === 1 ? undefined : `scale(${scale})`,
        }}
      >
        <h1>Make a picture</h1>
        <canvas ref={canvas} width={SIDE} height={SIDE} role="img" aria-label={describe(poster)} />
        <div className="year-choices">
          <fieldset>
            <legend>Show</legend>
            {choices.map(([key, name, hint]) => (
              <label key={key}>
                <input
                  type="checkbox"
                  checked={show[key]}
                  onChange={(event) => choose({ [key]: event.target.checked })}
                />
                <span>
                  {name}
                  {hint && <small>{hint}</small>}
                </span>
              </label>
            ))}
          </fieldset>
          <div>
            <button
              className="button primary"
              ref={save}
              aria-disabled={busy}
              onClick={() => void savePicture()}
            >
              Save picture…
            </button>
            <button className="button" onClick={() => void copyPicture()}>
              Copy picture
            </button>
          </div>
          <p role="status" data-state={state}>
            {says[state]}
          </p>
          <button className="button" onClick={back}>
            Back to the review
          </button>
        </div>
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
