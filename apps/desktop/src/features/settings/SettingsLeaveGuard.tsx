import { useId, useLayoutEffect, useRef, useState } from 'react'
import { registerSettingsLeaveHandler } from './navigation'
import './leave-guard.css'

type Props = {
  locked?: boolean
  onReturn: () => void
} & (
  | { kind: 'backup'; filename: string; onDiscard: () => void }
  | { kind: 'microphone'; onDiscard: () => void }
  | { kind: 'emojiLimits'; onDiscard?: never }
  | { kind: 'notifications'; onDiscard?: never }
  | { kind: 'profile'; onDiscard?: never }
)

const confirmations = {
  notifications: {
    title: 'Discard notification changes?',
    detail: 'Your saved notification settings will stay in effect.',
    keep: 'Keep editing',
    discard: 'Discard changes',
  },
  profile: {
    title: 'Discard profile changes?',
    detail:
      'Your profile has unsaved changes. Return to your profile to save them, or discard them and close Settings.',
    keep: 'Keep editing',
    discard: 'Discard changes',
  },
  microphone: {
    title: 'Discard the microphone change?',
    detail:
      'The microphone is still using its active mode. Return to Audio to apply your selection, or leave it as it is.',
    keep: 'Keep editing',
    discard: 'Discard change',
  },
  emojiLimits: {
    title: 'Discard the emoji limit changes?',
    detail:
      'Your emoji limits have unsaved changes. Return to Emoji limits to save them, or discard them.',
    keep: 'Keep editing',
    discard: 'Discard changes',
  },
}

export function SettingsLeaveGuard(props: Props) {
  const { kind, locked, onReturn, onDiscard } = props
  const [destination, setDestination] = useState<(() => void) | null>(null)
  const dialog = useRef<HTMLDialogElement>(null)
  const safeAction = useRef<HTMLButtonElement>(null)
  const id = useId()
  const scope = kind === 'profile' ? 'window' : 'page'
  const message =
    kind === 'backup'
      ? {
          title: 'Leave before saving the words?',
          detail: `If you haven’t kept the 12 words, you won’t be able to open ${props.filename}. You can make a new backup with new words.`,
          keep: 'Return to recovery words',
          discard: 'Leave backup',
        }
      : confirmations[kind]
  useLayoutEffect(
    () =>
      registerSettingsLeaveHandler((leave) => {
        if (!locked) setDestination((current) => current ?? leave)
      }, scope),
    [locked, scope],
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
      data-backup={kind === 'backup'}
      aria-labelledby={id}
      aria-describedby={id + '-detail'}
      onCancel={(event) => {
        event.preventDefault()
        event.stopPropagation()
        stay()
      }}
    >
      <h2 id={id}>{message.title}</h2>
      <p id={id + '-detail'}>{message.detail}</p>
      <div>
        <button ref={safeAction} type="button" className="button primary" onClick={stay}>
          {message.keep}
        </button>
        <button
          type="button"
          className="button secondary"
          onClick={() => {
            dialog.current?.close()
            setDestination(null)
            onDiscard?.()
            destination()
          }}
        >
          {message.discard}
        </button>
      </div>
    </dialog>
  )
}
