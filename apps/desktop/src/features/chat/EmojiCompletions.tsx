import { useState } from 'react'
import type { CustomEmoji } from '../emoji/useEmojiSet'
import type { Completion } from './rich-model'
import { spokenTone } from '../emoji/skin-tone'

/**
 * The `:` suggestions (#78): a heading, then each emoji with its `:name:`
 * and, for a custom emoji, the server's name. A row shown with the default
 * skin tone says the tone after the name, as the picker's cells do. `id` is the listbox's id; the
 * rows are `${id}-${index}`, which the message box points at.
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
  active: number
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
          </button>
        ))}
      </div>
    </div>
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
