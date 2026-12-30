// One place where an app shows: its picture, and what Sideband says when the app
// has stopped (#239, #244).
import { useCallback, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { AppForm } from './AppForm'
import { AppView } from './AppView'
import type { BridgeAbout } from '../../lib/generated/BridgeAbout'
import type { Data, Press, Raw } from './check'
import type { Rules } from './file'
import { readForm, type Form } from './forms'
import type { Save } from './installed'
import type { RunningApp } from './runner'
import { useApp, type Stopped } from './running'
import { useVisible } from './useVisible'
import type { AppPart } from './view'

const askView = (app: RunningApp, data: Data) => app.view(data)

export interface AppPlaceProps {
  server: string
  /** The app on this server. All its places share one copy. */
  id: string
  name: string
  icon?: ReactNode
  code: string
  data: Raw
  where: 'card' | 'beside' | 'room'
  /** Saves the changes that a press led to. Settles when the server has them. */
  save: Save
  /** What the app says about its data. Without it, forms don't open. */
  rules?: Rules
  /** Shows another round: the one that started on `day`, or the open one. */
  goTo?: (day: string | null) => void
  /** Starts a message in the chat beside it, if it has one. */
  talk?: (about: BridgeAbout) => void
  /** Goes to the app's own room. */
  openRoom?: () => void
  openProfile: (user: string) => void
  offline?: boolean
  /** Who to ask when it keeps stopping. Not when that is you, or someone who left. */
  addedBy?: { name: string; message: () => void }
}

export function AppPlace(props: AppPlaceProps) {
  const { server, id, name, icon, code, data, where, save, openProfile, offline, addedBy } = props
  const { rules, goTo, talk, openRoom } = props
  const place = useRef<HTMLDivElement>(null)
  const visible = useVisible(place)
  const {
    shown: parts,
    stopped,
    act,
    question,
    startAgain,
  } = useApp({ id, code, data }, visible, askView)
  const [open, setOpen] = useState<{ name: string; form: Form; entry: string } | null>(null)
  const send = useCallback(
    async (action: Press) => {
      if ('about' in action) {
        // While someone tries an app, there is nobody to talk to.
        return talk?.(action.about)
      }
      if ('opens' in action) return openRoom?.()
      if (!('form' in action)) return save(await act(action))
      const { form: name, id: entry } = action
      try {
        const form = readForm(await question((app) => app.form(name)), rules, name)
        if (!form.adds && !entry) throw new Error(`forms.${name} needs an id, from the button.`)
        setOpen({ name, form, entry })
      } catch (error) {
        // Members only hear that it didn't work. This is for whoever makes the app.
        console.warn('A form didn’t open:', error)
        throw error
      }
    },
    [act, question, rules, save, talk, openRoom],
  )
  const round = data.round as { day: string; open: boolean } | undefined
  const days = rules?.round?.every === 'week' ? 7 : 1
  const rounds = goTo &&
    round && {
      before: () => goTo(moved(round.day, -days)),
      after: round.open ? undefined : () => goTo(moved(round.day, days)),
    }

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
      <AppView {...{ server, parts, send, openProfile, rounds, offline }} />
    </div>
  )
  return (
    <div ref={place} className="app-place" data-where={where} data-stopped={!!stopped || undefined}>
      {where !== 'card' && message}
      {picture}
      {where === 'card' && message}
      {open && rules && (
        <AppForm
          {...{ server, rules, data, save }}
          app={name}
          place={id}
          form={open.form}
          entry={open.entry}
          roundName={roundName(parts)}
          offline={!!offline}
          check={(item, kept) => question((app) => app.check(open.name, data, item, kept))}
          read={(pictures) => question((app) => app.read(open.name, data, pictures))}
          see={goTo}
          close={() => setOpen(null)}
        />
      )}
    </div>
  )
}

const moved = (day: string, by: number) =>
  new Date(Date.parse(day) + by * 86_400_000).toISOString().slice(0, 10)

/** What the app calls the round that shows, if it says so. */
function roundName(parts: AppPart[] | null): string {
  for (const part of parts ?? []) {
    if (part.kind === 'earlier') return part.name
    const inside =
      part.kind === 'row' || part.kind === 'column'
        ? part.parts
        : part.kind === 'tabs'
          ? [...part.start, ...part.end]
          : []
    const found = roundName(inside)
    if (found) return found
  }
  return ''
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
