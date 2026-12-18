import type { Ref } from 'react'
import { bindingLabel } from '../../voice/microphone'

type Props = {
  buttonRef?: Ref<HTMLButtonElement>
  compact?: boolean
  binding: string
  mouse: boolean
  disabled: boolean
  capturing: boolean
  onCapture: (capturing: boolean) => void
  onChange: (code: string) => void
}

export function TalkKey({
  buttonRef,
  compact,
  binding,
  mouse,
  disabled,
  capturing,
  onCapture,
  onChange,
}: Props) {
  function record(code: string) {
    onChange(code)
    onCapture(false)
  }
  const label = binding ? (compact ? '' : 'In-app key · ') + bindingLabel(binding) : 'Set up key'
  const prompt = mouse ? 'Press a key or mouse button' : 'Press a key'
  return (
    <>
      <button
        ref={buttonRef}
        type="button"
        disabled={disabled}
        className={
          compact || (binding && !capturing)
            ? 'button secondary'
            : capturing
              ? 'capture-key'
              : 'button primary'
        }
        onClick={(event) => {
          event.currentTarget.focus()
          onCapture(!compact || !capturing)
        }}
        onBlur={() => {
          if (compact && capturing) onCapture(false)
        }}
        onKeyDown={(event) => {
          if (!capturing || event.key === 'Tab') return
          event.preventDefault()
          event.stopPropagation()
          if (event.key === 'Escape') {
            onCapture(false)
            return
          }
          if (
            !event.code ||
            event.repeat ||
            event.nativeEvent.isComposing ||
            ['Shift', 'Control', 'Alt', 'Meta', 'Unidentified'].includes(event.key)
          )
            return
          record(event.code)
        }}
        onPointerDown={(event) => {
          if (capturing && mouse && event.button > 0) {
            event.preventDefault()
            record('Mouse' + event.button)
          }
        }}
        onContextMenu={(event) => event.preventDefault()}
      >
        {capturing ? (compact ? 'Cancel key' : prompt) : label}
      </button>
      {!compact && capturing && (
        <button type="button" onClick={() => onCapture(false)}>
          Cancel
        </button>
      )}
    </>
  )
}
