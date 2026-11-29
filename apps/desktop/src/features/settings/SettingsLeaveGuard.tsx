import { useId, useLayoutEffect, useRef, useState } from 'react'
import { registerSettingsLeaveHandler } from './navigation'
import './leave-guard.css'

type Props = {
  filename?: string
  locked?: boolean
  onReturn: () => void
  onDiscard: () => void
}

export function SettingsLeaveGuard({ filename, locked, onReturn, onDiscard }: Props) {
  const [destination, setDestination] = useState<(() => void) | null>(null)
  const dialog = useRef<HTMLDialogElement>(null)
  const safeAction = useRef<HTMLButtonElement>(null)
  const id = useId()
  const backup = filename !== undefined
  useLayoutEffect(
    () =>
      registerSettingsLeaveHandler((leave) => {
        if (!locked) setDestination((current) => current ?? leave)
      }),
    [locked],
  )
  useLayoutEffect(() => {
    if (!destination) return
    const element = dialog.current
    element?.showModal()
    safeAction.current?.focus()
    return () => element?.close()
  }, [destination])
  if (!destination) return null

  function stay() {
    dialog.current?.close()
    setDestination(null)
    onReturn()
  }

  return (
    <dialog
      ref={dialog}
      className="settings-leave-guard"
      data-backup={backup}
      aria-labelledby={id}
      aria-describedby={id + '-detail'}
      onCancel={(event) => {
        event.preventDefault()
        event.stopPropagation()
        stay()
      }}
    >
      <h2 id={id}>
        {backup ? 'Leave before saving the words?' : 'Discard the microphone change?'}
      </h2>
      <p id={id + '-detail'}>
        {backup
          ? `If you haven’t kept the 12 words, you won’t be able to open ${filename}. You can make a new backup with new words.`
          : 'The microphone is still using its active mode. Return to Audio to apply your selection, or leave it as it is.'}
      </p>
      <div>
        <button ref={safeAction} type="button" className="button primary" onClick={stay}>
          {backup ? 'Return to recovery words' : 'Keep editing'}
        </button>
        <button
          type="button"
          className="button secondary"
          onClick={() => {
            dialog.current?.close()
            setDestination(null)
            onDiscard()
            destination()
          }}
        >
          {backup ? 'Leave backup' : 'Discard change'}
        </button>
      </div>
    </dialog>
  )
}
