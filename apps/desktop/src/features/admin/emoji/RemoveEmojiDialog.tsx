import { useId, useLayoutEffect, useRef } from 'react'
import type { EmojiView } from '../../emoji/api'
import { useTime } from '../../display/time'

/**
 * “Remove :tapeloop:?” from the Manage emoji page. Focus starts on Keep emoji;
 * Escape keeps the emoji. The caller returns focus once the dialog closes.
 */
export function RemoveEmojiDialog({
  emoji,
  addedBy,
  busy,
  paused = false,
  error,
  keep,
  remove,
}: {
  emoji: EmojiView
  /** “Mina”, or “You” for your own emoji. */
  addedBy: string
  busy: boolean
  paused?: boolean
  error: string
  keep: () => void
  remove: () => void
}) {
  const { addedOn } = useTime()
  const dialog = useRef<HTMLDialogElement>(null)
  const keepButton = useRef<HTMLButtonElement>(null)
  const id = useId()
  useLayoutEffect(() => {
    const element = dialog.current
    element?.showModal()
    keepButton.current?.focus()
    return () => element?.close()
  }, [])
  const name = `:${emoji.name}:`
  return (
    <dialog
      ref={dialog}
      className="emoji-admin-remove-dialog"
      aria-labelledby={`${id}-title`}
      aria-describedby={`${id}-text ${id}-held ${id}-who`}
      onCancel={(event) => {
        event.preventDefault()
        event.stopPropagation()
        if (!busy) keep()
      }}
    >
      <h2 id={`${id}-title`}>Remove {name}?</h2>
      <p id={`${id}-text`}>
        Messages that use it will show {name} as text. Reactions with it stay and show as text too.
      </p>
      <p id={`${id}-held`} className="emoji-admin-remove-held">
        For 30 days only members with Manage emoji can add a new emoji named {name}.
      </p>
      <p id={`${id}-who`}>
        {addedBy} added it on {addedOn(emoji.createdAt)}. The image stops loading for everyone
        straight away.
      </p>
      {error && (
        <p role="alert" className="emoji-admin-remove-error">
          {error}
        </p>
      )}
      <div>
        <button
          ref={keepButton}
          type="button"
          className="button secondary"
          aria-disabled={busy}
          onClick={() => {
            if (!busy) keep()
          }}
        >
          Keep emoji
        </button>
        <button
          type="button"
          className="button emoji-admin-remove-confirm"
          aria-disabled={busy || paused}
          onClick={() => {
            if (!busy && !paused) remove()
          }}
        >
          Remove emoji
        </button>
      </div>
    </dialog>
  )
}
