// Draws what an app shows (#244). Text and buttons look like the rest of
// Sideband. Inside a scene, the author decides.
import { ChevronLeft, ChevronRight, LoaderCircle, Reply } from 'lucide-react'
import { useState, type CSSProperties, type ReactNode } from 'react'
import { errorText, openChatLink } from '../chat/api'
import { CardButton } from '../chat/AppCard'
import { AppPerson } from './AppPerson'
import { AppTable } from './AppTable'
import { AppTabs } from './AppTabs'
import type { Press } from './check'
import { FAILED, usePresses, type Presses } from './presses'
import { Scene } from './Scene'
import type { AppPart } from './view'
import '../chat/app-card.css'
import './app-view.css'

export interface Rounds {
  before?: () => void
  after?: () => void
}

interface AppViewProps {
  server: string
  parts: AppPart[]
  /** Settles when the server has taken the press, and fails if it didn't. */
  send: (action: Press) => Promise<void>
  /** Ways to the round before and after the one that shows. */
  rounds?: Rounds
  openProfile: (user: string) => void
  /** The picture stays, but nothing in it can be pressed. */
  offline?: boolean
}

export function AppView({
  server,
  parts,
  send,
  openProfile,
  rounds = {},
  offline = false,
}: AppViewProps) {
  const presses = usePresses(parts, send, offline)
  const [error, setError] = useState('')
  const follow = (link: string) => {
    setError('')
    void openChatLink(link).catch((e) => setError(errorText(e)))
  }
  const { notes, alone } = whereItFailed(parts, presses)
  const draw = (part: AppPart, at: string): ReactNode => {
    switch (part.kind) {
      case 'text': {
        const failed = notes.has(at)
        return (
          <div
            key={at}
            className="card-text"
            data-style={part.style}
            data-dot={(part.dot && !failed) || undefined}
            style={part.dot ? ({ '--dot': part.dot } as CSSProperties) : undefined}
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
      case 'person':
        return <AppPerson key={at} {...{ server, part, openProfile }} />
      case 'earlier':
        return <Earlier key={at} part={part} rounds={rounds} />
      case 'tabs':
        return (
          <AppTabs
            key={at}
            labels={part.tabs.map((tab) => tab.label)}
            start={part.start.map((inner, index) => draw(inner, `${at}.start.${index}`))}
            end={part.end.map((inner, index) => draw(inner, `${at}.end.${index}`))}
          >
            {(tab) =>
              part.tabs[tab]!.parts.map((inner, index) => draw(inner, `${at}.${tab}.${index}`))
            }
          </AppTabs>
        )
      case 'table':
        return (
          <AppTable
            key={at}
            part={part}
            person={(part) => <AppPerson {...{ server, part, openProfile }} />}
            reply={(cell, column) => {
              const place = inTable(at, column, cell)
              const words = cell.parts.map((part) => (part.kind === 'text' ? part.text : ''))
              return (
                <button
                  type="button"
                  className="app-reply"
                  aria-label={`Reply about ${words.join(', ')}`}
                  title="Reply"
                  aria-disabled={presses.blocked(place) || undefined}
                  onClick={() => presses.press(place, cell.talks!)}
                >
                  <Reply size={15} aria-hidden="true" />
                </button>
              )
            }}
          >
            {(cell, column) => cell.kind !== 'plain' && draw(cell, inTable(at, column, cell))}
          </AppTable>
        )
    }
  }
  return (
    <div className="app-view app-parts card-parts" data-offline={offline || undefined}>
      {parts.map((part, index) => draw(part, `${index}`))}
      {(alone || error) && (
        <div className="card-text" data-style="note" data-failed role="alert">
          {error || FAILED}
        </div>
      )}
    </div>
  )
}

/** The round that shows, between arrows to those beside it. */
function Earlier({
  part: { name, says },
  rounds: { before, after },
}: {
  part: Extract<AppPart, { kind: 'earlier' }>
  rounds: Rounds
}) {
  return (
    <div className="app-earlier">
      <div>
        <strong dir="auto" aria-live="polite">
          {name}
        </strong>
        {says && <span dir="auto">{says}</span>}
      </div>
      <button
        type="button"
        aria-label="Earlier"
        title="Earlier"
        aria-disabled={!before || undefined}
        onClick={before}
      >
        <ChevronLeft size={18} aria-hidden="true" />
      </button>
      <button
        type="button"
        aria-label="Later"
        title="Later"
        aria-disabled={!after || undefined}
        onClick={after}
      >
        <ChevronRight size={18} aria-hidden="true" />
      </button>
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
  type Found = { at: string; kind: 'note' | 'action' }[]
  const isNote = (item: { kind: string }) => item.kind === 'note'
  const search = (parts: AppPart[], before: string) => {
    const all = parts.map((part, index) => {
      const found: Found = []
      look(part, `${before}${index}`, found)
      return found
    })
    all.forEach((found, index) =>
      found.forEach(({ at, kind }, i) => {
        if (kind !== 'action' || presses.state(at) !== 'failed') return
        const note =
          found.slice(0, i).filter(isNote).at(-1) ??
          found.slice(i).find(isNote) ??
          all[index - 1]?.filter(isNote).at(-1)
        if (note) notes.add(note.at)
        else alone = true
      }),
    )
  }
  const look = (part: AppPart, at: string, found: Found) => {
    if (part.kind === 'action') found.push({ at, kind: 'action' })
    else if (part.kind === 'text' && part.style === 'note') found.push({ at, kind: 'note' })
    else if (part.kind === 'row' || part.kind === 'column')
      part.parts.forEach((inner, i) => look(inner, `${at}.${i}`, found))
    else if (part.kind === 'tabs') {
      part.start.forEach((inner, i) => look(inner, `${at}.start.${i}`, found))
      part.end.forEach((inner, i) => look(inner, `${at}.end.${i}`, found))
      part.tabs.forEach((tab, i) => search(tab.parts, `${at}.${i}.`))
    } else if (part.kind === 'table')
      part.rows.forEach((row) =>
        row.forEach((cell, column) => {
          if (cell?.kind === 'action') found.push({ at: inTable(at, column, cell), kind: 'action' })
        }),
      )
  }
  search(parts, '')
  return { notes, alone }
}

/** Rows can move while a press is on its way, so what it does tells them apart. */
const inTable = (at: string, column: number, cell: object) =>
  `${at}.${column}.${'action' in cell || 'talks' in cell ? JSON.stringify(cell) : ''}`
