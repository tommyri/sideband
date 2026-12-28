// One place where an app shows: its picture, and what Sideband says when the app
// has stopped (#239, #244).
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { AppView } from './AppView'
import type { Action, Data } from './check'
import { useAppView, type Stopped } from './running'

export interface AppPlaceProps {
  server: string
  /** The app on this server. All its places share one copy. */
  id: string
  name: string
  icon?: ReactNode
  code: string
  data: Data
  where: 'card' | 'beside' | 'room'
  /** Saves the changes that a press led to. Settles when the server has them. */
  save: (changes: Data) => Promise<void>
  openProfile: (user: string) => void
  offline?: boolean
  /** Who to ask when it keeps stopping. Not when that is you, or someone who left. */
  addedBy?: { name: string; message: () => void }
}

export function AppPlace(props: AppPlaceProps) {
  const { server, id, name, icon, code, data, where, save, openProfile, offline, addedBy } = props
  const place = useRef<HTMLDivElement>(null)
  const visible = useVisible(place)
  const { parts, stopped, act, startAgain } = useAppView(id, code, data, visible)
  const send = useCallback(async (action: Action) => save(await act(action)), [act, save])

  // If the keyboard was inside the app, it goes on in the message.
  const focused = useRef(false)
  useLayoutEffect(() => {
    if (stopped && focused.current)
      place.current!.querySelector<HTMLElement>('.app-stopped button')?.focus()
    focused.current = false
  }, [stopped])

  const message = stopped && (
    <StoppedMessage
      {...{ stopped, name, icon, addedBy }}
      startAgain={startAgain!}
      shape={!parts || stopped.why === 'unavailable' ? 'alone' : where === 'card' ? 'row' : 'bar'}
    />
  )
  const picture = parts && stopped?.why !== 'unavailable' && (
    <div
      className="app-picture"
      inert={!!stopped}
      onFocus={() => (focused.current = true)}
      onBlur={() => {
        // Becoming inert takes the focus away before Sideband hears about it.
        requestAnimationFrame(() => {
          if (!place.current?.querySelector('.app-picture')?.contains(document.activeElement))
            focused.current = false
        })
      }}
    >
      <AppView {...{ server, parts, send, openProfile, offline }} />
    </div>
  )
  return (
    <div ref={place} className="app-place" data-where={where} data-stopped={!!stopped || undefined}>
      {where !== 'card' && message}
      {picture}
      {where === 'card' && message}
    </div>
  )
}

function useVisible(place: React.RefObject<HTMLElement | null>) {
  const [visible, setVisible] = useState(true)
  useEffect(() => {
    const observer = new IntersectionObserver(([entry]) => setVisible(entry!.isIntersecting))
    observer.observe(place.current!)
    return () => observer.disconnect()
  }, [place])
  return visible
}

/** The approved words: "App stopped · #239" in the FigCraft workspace. */
function words(name: string, { why, help, again }: Stopped, addedBy?: string) {
  if (why === 'unavailable')
    return {
      title: 'Apps can’t run on this computer',
      body: `Sideband can’t keep apps separate from everything else here, so it doesn’t run any. Chat and voice still work as usual. ${help}`,
    }
  if (again && addedBy) {
    const still = {
      time: 'It still takes too long.',
      memory: 'It still uses too much memory.',
      fault: 'Something in it still goes wrong.',
    }[why]
    return {
      title: `${name} stopped again`,
      body: `${still} ${addedBy} added it and can look for an update.`,
    }
  }
  const reason = {
    time: 'It took too long to answer.',
    memory: 'It used too much memory.',
    fault: 'Something in it went wrong.',
  }[why]
  return {
    title: again ? `${name} stopped again` : `${name} stopped on this computer`,
    body: `${reason} Everything shared in it is safe.`,
  }
}

function StoppedMessage({
  stopped,
  name,
  icon,
  addedBy,
  startAgain,
  shape,
}: {
  stopped: Stopped
  name: string
  icon: ReactNode
  addedBy?: AppPlaceProps['addedBy']
  startAgain: () => void
  shape: 'bar' | 'row' | 'alone'
}) {
  const { title, body } = words(name, stopped, addedBy?.name)
  const none = stopped.why === 'unavailable'
  const person = stopped.again && !none && shape !== 'row' ? addedBy : undefined
  return (
    <div className="app-stopped" data-shape={shape}>
      {shape === 'alone' && icon}
      <div role="status">
        {shape === 'row' ? (
          <span>{title}</span>
        ) : (
          <>
            <strong>{title}</strong>
            <p>{body.trim()}</p>
          </>
        )}
      </div>
      <div className="app-stopped-buttons">
        <button
          type="button"
          className="app-button"
          data-main={(shape === 'bar' && !person) || undefined}
          onClick={startAgain}
        >
          {none ? 'Try again' : 'Start again'}
        </button>
        {person && (
          <button type="button" className="app-button" data-main onClick={person.message}>
            Message {person.name}
          </button>
        )}
      </div>
    </div>
  )
}
