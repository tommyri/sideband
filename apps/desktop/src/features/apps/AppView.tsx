// Draws what an app shows (#244). Text and buttons look like the rest of
// Sideband. Inside a scene, the author decides.
import { LoaderCircle } from 'lucide-react'
import { useState } from 'react'
import { errorText, openChatLink } from '../chat/api'
import { CardButton } from '../chat/AppCard'
import type { Action } from './check'
import { FAILED, usePresses, type Presses } from './presses'
import { Scene } from './Scene'
import type { AppPart } from './view'
import '../chat/app-card.css'
import './app-view.css'

interface AppViewProps {
  server: string
  parts: AppPart[]
  /** Settles when the server has taken the press, and fails if it didn't. */
  send: (action: Action) => Promise<void>
  openProfile: (user: string) => void
  /** The picture stays, but nothing in it can be pressed. */
  offline?: boolean
}

export function AppView({ server, parts, send, openProfile, offline = false }: AppViewProps) {
  const presses = usePresses(parts, send, offline)
  const [error, setError] = useState('')
  const follow = (link: string) => {
    setError('')
    void openChatLink(link).catch((e) => setError(errorText(e)))
  }
  const { notes, alone } = whereItFailed(parts, presses)
  const draw = (part: AppPart, at: string) => {
    switch (part.kind) {
      case 'text': {
        const failed = notes.has(at)
        return (
          <div
            key={at}
            className="card-text"
            data-style={part.style}
            data-failed={failed || undefined}
            role={failed ? 'alert' : undefined}
            dir="auto"
          >
            {failed ? FAILED : part.text}
          </div>
        )
      }
      case 'link':
        return <CardButton key={at} part={part} follow={follow} />
      case 'action':
        return <ActionButton key={at} part={part} at={at} presses={presses} />
      case 'scene':
        return <Scene key={at} scene={part.scene} at={at} {...{ server, presses, openProfile }} />
      case 'row':
      case 'column':
        return (
          <div key={at} className={part.kind === 'row' ? 'card-row' : 'card-column card-parts'}>
            {part.parts.map((inner, index) => draw(inner, `${at}.${index}`))}
          </div>
        )
    }
  }
  return (
    <div className="app-view card-parts" data-offline={offline || undefined}>
      {parts.map((part, index) => draw(part, `${index}`))}
      {(alone || error) && (
        <div className="card-text" data-style="note" data-failed role="alert">
          {error || FAILED}
        </div>
      )}
    </div>
  )
}

function ActionButton({
  part: { label, main, action },
  at,
  presses,
}: {
  part: Extract<AppPart, { kind: 'action' }>
  at: string
  presses: Presses
}) {
  const waiting = presses.state(at) === 'waiting'
  return (
    <button
      type="button"
      className="app-button"
      data-main={main || undefined}
      data-waiting={waiting || undefined}
      // It keeps the focus while it's on its way.
      aria-disabled={presses.blocked(at) || undefined}
      onClick={() => presses.press(at, action)}
    >
      {waiting && <LoaderCircle size={15} aria-hidden="true" />}
      {label}
      {waiting && <span className="sr-only">, sending</span>}
    </button>
  )
}

/**
 * The words about a failed press stand where the status was, so that nothing
 * moves: in the nearest note of the same part, or of the one above it.
 */
function whereItFailed(parts: AppPart[], presses: Presses) {
  const notes = new Set<string>()
  let alone = false
  const all = parts.map((part, index) => {
    const found: { at: string; kind: 'note' | 'action' }[] = []
    const look = (part: AppPart, at: string) => {
      if (part.kind === 'action') found.push({ at, kind: 'action' })
      if (part.kind === 'text' && part.style === 'note') found.push({ at, kind: 'note' })
      if (part.kind === 'row' || part.kind === 'column')
        part.parts.forEach((inner, i) => look(inner, `${at}.${i}`))
    }
    look(part, `${index}`)
    return found
  })
  all.forEach((found, index) =>
    found.forEach(({ at, kind }, i) => {
      if (kind !== 'action' || presses.state(at) !== 'failed') return
      const isNote = (item: { kind: string }) => item.kind === 'note'
      const note =
        found.slice(0, i).filter(isNote).at(-1) ??
        found.slice(i).find(isNote) ??
        all[index - 1]?.filter(isNote).at(-1)
      if (note) notes.add(note.at)
      else alone = true
    }),
  )
  return { notes, alone }
}
