import { useState } from 'react'
import type { CustomEmoji } from '../emoji/useEmojiSet'
import type { Completion } from './rich-model'
import { spokenTone } from '../emoji/skin-tone'

/**
 * The `:` suggestions (#78): a heading, then each emoji with its `:name:`
 * and, for a custom emoji, the server's name. A row shown with the default
 * skin tone says the tone after the name, as the picker's cells do. `id` is the listbox's id; the
 * rows are `${id}-${index}`, which the message box points at. `active` is the
 * row that Enter picks, or null when Enter sends the text; a key cap names the
 * key that picks its row (#309).
 */
export function EmojiCompletions({
  id,
  typed,
  options,
  active,
  server,
  onSelect,
}: {
  id: string
  typed: string
  options: Completion<CustomEmoji>[]
  active: number | null
  server: string | null
  onSelect: (index: number) => void
}) {
  const label = `Emoji matching :${typed}`
  return (
    <div className="chat-completions chat-emoji-completions">
      {/* Shown in capitals; the list's own name keeps the typed case. */}
      <span className="chat-completions-heading" aria-hidden="true">
        {label}
      </span>
      <span className="chat-completions-hint" aria-hidden="true">
        ↑ ↓ to choose
      </span>
      <div role="listbox" id={id} aria-label={label}>
        {options.map((option, index) => (
          <button
            type="button"
            role="option"
            className="completion-emoji-row"
            aria-selected={index === active}
            aria-label={
              option.custom && server
                ? `:${option.name}:, ${server}`
                : option.tone
                  ? `:${option.name}:, ${spokenTone(option.tone)}`
                  : `:${option.name}:`
            }
            id={`${id}-${index}`}
            tabIndex={-1}
            key={option.value}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => onSelect(index)}
          >
            {option.custom ? (
              <SuggestionImage src={option.custom.image} />
            ) : (
              <span className="completion-emoji" aria-hidden="true">
                {option.glyph}
              </span>
            )}
            <span className="completion-name">:{option.name}:</span>
            {option.custom && server && <span className="completion-server">{server}</span>}
            {index === (active ?? 0) && (
              <span className="completion-key" aria-hidden="true">
                {active === null ? 'Tab' : 'Enter'}
              </span>
            )}
          </button>
        ))}
      </div>
    </div>
  )
}

/**
 * Says which key picks an emoji while no row is selected, as a screen reader
 * has no active row to read then. It stays in the page, empty, because a
 * reader may miss a live region that arrives with its text.
 */
export function EmojiCompletionsNotice({ options }: { options: Completion<CustomEmoji>[] }) {
  const [first] = options
  return (
    <span className="sr-only" aria-live="polite" aria-atomic="true">
      {first &&
        `${options.length} emoji suggestion${options.length === 1 ? '' : 's'}. ` +
          `Press Tab for :${first.name}:, or use the arrow keys to choose.`}
    </span>
  )
}

/** An image that fails leaves its place empty; the row still names the emoji. */
function SuggestionImage({ src }: { src: string }) {
  const [failed, setFailed] = useState<string | null>(null)
  if (failed === src)
    return <span className="completion-emoji" data-state="failed" aria-hidden="true" />
  return (
    <img
      className="completion-emoji"
      src={src}
      alt=""
      width={22}
      height={22}
      onError={() => setFailed(src)}
    />
  )
}
