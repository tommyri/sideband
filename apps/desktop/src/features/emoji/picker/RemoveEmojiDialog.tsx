// “Remove :name:?” from the picker's menu on an emoji the member added
// (#78). Focus starts on Keep emoji. The Manage emoji page has its own
// confirmation; the two can become one.
import { useId, useRef, useState } from 'react'
import { removeEmoji, type EmojiView } from '../api'
import { asEmojiError, shortDate } from './validation'
import { Modal } from './Modal'

export function RemoveEmojiDialog({
  server,
  emoji,
  onClose,
}: {
  server: string
  emoji: EmojiView
  onClose: (removed: boolean) => void
}) {
  const id = useId()
  const keep = useRef<HTMLButtonElement>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const name = `:${emoji.name}:`
  return (
    <Modal
      className="emoji-dialog emoji-remove-dialog"
      labelledBy={`${id}-title`}
      describedBy={`${id}-detail`}
      initialFocus={keep}
      onClose={() => {
        if (!busy) onClose(false)
      }}
    >
      <h2 id={`${id}-title`}>Remove {name}?</h2>
      <div id={`${id}-detail`}>
        <p>
          Messages that use it will show {name} as text. Reactions with it stay and show as text
          too.
        </p>
        <p className="emoji-remove-hold">
          For 30 days only members with Manage emoji can add a new emoji named {name}.
        </p>
        <p>
          You added it on {shortDate(emoji.createdAt)}. The image stops loading for everyone
          straight away.
        </p>
      </div>
      {error && (
        <p className="emoji-dialog-error" role="alert">
          {error}
        </p>
      )}
      <div className="emoji-remove-actions">
        <button
          ref={keep}
          type="button"
          className="button secondary"
          disabled={busy}
          onClick={() => onClose(false)}
        >
          Keep emoji
        </button>
        <button
          type="button"
          className="button emoji-remove-confirm"
          disabled={busy}
          onClick={async () => {
            setBusy(true)
            setError('')
            try {
              await removeEmoji(server, emoji.id)
              onClose(true)
            } catch (caught) {
              const error = asEmojiError(caught)
              // Someone else removed it first: it is gone, as asked.
              if (error.code === 'not_found') {
                onClose(true)
                return
              }
              // Not drawn: the server's own explanation, so the emoji is not
              // silently kept.
              setError(error.message || `Couldn’t remove ${name}.`)
              setBusy(false)
            }
          }}
        >
          Remove emoji
        </button>
      </div>
    </Modal>
  )
}
