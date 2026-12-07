// The composer's Emoji tool (#99), its third after Attach and Format. It
// opens the picker above itself; a choice is inserted at the caret, the picker
// closes and focus returns to the message field. Escape returns focus here.
import { Smile } from 'lucide-react'
import { useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { EmojiPicker } from './EmojiPicker'
import type { EmojiChoice } from './model'
import { useDismiss } from './useDismiss'

export function ComposerEmojiTool({
  server,
  disabled,
  onChoose,
}: {
  server: string
  disabled: boolean
  /** Inserts the choice into the message and focuses the field. */
  onChoose: (choice: EmojiChoice) => void
}) {
  const [open, setOpen] = useState(false)
  const [button, setButton] = useState<HTMLButtonElement | null>(null)
  const panel = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<{ left: number; bottom: number } | null>(null)

  // Above the composer, 8 px out from the tool's left edge and 8 px above the
  // composer, as drawn.
  useLayoutEffect(() => {
    if (!open) return
    const measure = () => {
      const tool = button?.getBoundingClientRect()
      const composer = button?.closest('form')?.getBoundingClientRect()
      if (!tool) return
      setPlace({
        left: Math.max(8, Math.min(tool.left - 8, window.innerWidth - 352 - 8)),
        bottom: window.innerHeight - (composer?.top ?? tool.top) + 8,
      })
    }
    measure()
    window.addEventListener('resize', measure)
    return () => window.removeEventListener('resize', measure)
  }, [open, button])

  // A press outside closes the picker; its own dialogs sit inside it.
  useDismiss(panel, () => setOpen(false), button)

  return (
    <>
      <button
        ref={setButton}
        type="button"
        className="compose-tool"
        aria-label="Emoji"
        title="Emoji"
        aria-haspopup="dialog"
        aria-expanded={open}
        data-open={open ? '' : undefined}
        disabled={disabled}
        onClick={() => setOpen((value) => !value)}
      >
        <Smile size={18} aria-hidden="true" />
      </button>
      {open &&
        createPortal(
          <div
            ref={panel}
            className="emoji-picker-anchor"
            style={place ? { left: place.left, bottom: place.bottom } : { visibility: 'hidden' }}
            // React events bubble through the portal to the composer's form,
            // which would attach a pasted or dropped file to the message.
            onPaste={(event) => event.stopPropagation()}
            onDragOver={(event) => {
              event.stopPropagation()
              if (event.dataTransfer.types.includes('Files')) {
                event.preventDefault()
                event.dataTransfer.dropEffect = 'none'
              }
            }}
            onDrop={(event) => {
              event.stopPropagation()
              event.preventDefault()
            }}
          >
            <EmojiPicker
              server={server}
              onChoose={(choice) => {
                setOpen(false)
                onChoose(choice)
              }}
              onClose={() => {
                setOpen(false)
                button?.focus()
              }}
            />
          </div>,
          button?.closest('.app-shell') ?? document.body,
        )}
    </>
  )
}
