// Everyone who reacted to a message (#79), as drawn in “Who reacted ·
// everyone, grouped by emoji”: one group per emoji in counter order, names
// in three columns, “Alex (you)” and “Riley (left Night Shift)” in Muted.
// Focus starts on the first group heading; Tab and the arrow keys move
// through the groups. Escape or Close returns focus to the counter.
import { X } from 'lucide-react'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { ReactorView } from '../../lib/generated/ReactorView'
import type { EmojiSet } from '../emoji/useEmojiSet'
import { listReactions } from './api'
import { ReactionEmoji } from './ReactionEmoji'
import { customName, reactorName, spokenEmoji, type Counter } from './model'

type Group =
  { status: 'loading' } | { status: 'failed' } | { status: 'ready'; reactors: ReactorView[] }

/** Names a page holds when no limit is asked for (the server's default). */
const PAGE = 100

/**
 * Every name for one emoji, page by page: at most enough pages for `count`
 * names and one more, and none once `active` says the read is no longer
 * wanted (the dialog closed or the counts moved).
 */
async function everyone(
  server: string,
  message: string,
  emoji: string,
  count: number,
  active: () => boolean,
) {
  const reactors: ReactorView[] = []
  let cursor: string | undefined
  let pages = Math.floor(count / PAGE) + 2
  do {
    const page = await listReactions(server, message, emoji, { cursor })
    if (!active()) return null
    reactors.push(...page.reactors)
    // A cursor that does not move would never end.
    cursor = page.next === cursor ? undefined : page.next
    pages -= 1
  } while (cursor && pages > 0)
  return reactors
}

export function EveryoneDialog({
  server,
  serverName,
  message,
  subtitle,
  counters,
  revision,
  emoji,
  onClose,
  returnTo,
}: {
  server: string
  serverName: string
  message: string
  /** “Owen’s message in #general”; the total is added. */
  subtitle: string
  counters: readonly Counter[]
  /** The message's reaction revision: moves on every reaction change. */
  revision: number
  emoji: EmojiSet
  onClose: () => void
  /** Where focus goes once the dialog has closed: the counter it opened from. */
  returnTo: () => HTMLElement | null | undefined
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [groups, setGroups] = useState<ReadonlyMap<string, { count: number; group: Group }>>(
    new Map(),
  )
  const total = counters.reduce((sum, c) => sum + c.count, 0)
  // A group is read when it is new, its count changed, or the message's
  // reactions changed at all (`revision`): who reacted can change at the
  // same count. One request at a time keeps clear of the command rate limit.
  const wanted = `${revision}\n${counters.map((c) => `${c.key}\n${c.count}`).join('\n')}`
  // What each group was read at (count and revision), once it is shown.
  const loaded = useRef(new Map<string, string>())
  const latest = useRef(counters)
  useEffect(() => {
    latest.current = counters
  })
  useEffect(() => {
    let active = true
    const live = () => active
    void (async () => {
      for (const counter of latest.current) {
        if (!active) return
        const { key, count } = counter
        const at = `${count}@${revision}`
        if (loaded.current.get(key) === at) continue
        // Names already shown stay while the group is read again.
        setGroups((old) =>
          old.get(key)?.group.status === 'ready'
            ? old
            : new Map(old).set(key, { count, group: { status: 'loading' } }),
        )
        let group: Group
        try {
          const reactors = await everyone(server, message, counter.emoji, count, live)
          if (!reactors || !active) return
          group = { status: 'ready', reactors }
        } catch {
          if (!active) return
          group = { status: 'failed' }
        }
        // Recorded only for a read that is still wanted and shown.
        if (group.status === 'ready') loaded.current.set(key, at)
        setGroups((old) => new Map(old).set(key, { count, group }))
      }
    })()
    return () => {
      active = false
    }
  }, [wanted, revision, server, message])

  const back = useRef(returnTo)
  useLayoutEffect(() => {
    back.current = returnTo
  })
  useLayoutEffect(() => {
    const element = dialog.current
    if (!element) return
    if (!element.open) element.showModal()
    element.querySelector<HTMLElement>('.everyone-group h3')?.focus()
    return () => {
      element.close()
      // Only now: while the modal dialog is open, the rest of the page is inert.
      back.current()?.focus()
    }
  }, [])

  const headings = () =>
    Array.from(dialog.current?.querySelectorAll<HTMLElement>('.everyone-group h3') ?? [])

  return (
    <dialog
      ref={dialog}
      className="everyone-dialog"
      aria-labelledby="everyone-title"
      aria-describedby="everyone-subtitle"
      onCancel={(event) => {
        event.preventDefault()
        onClose()
      }}
      onKeyDown={(event) => {
        // Keys here never reach the window's voice shortcuts.
        event.stopPropagation()
        const list = headings()
        const at = list.indexOf(document.activeElement as HTMLElement)
        if (at < 0) return
        const next =
          event.key === 'ArrowDown'
            ? at + 1
            : event.key === 'ArrowUp'
              ? at - 1
              : event.key === 'Home'
                ? 0
                : event.key === 'End'
                  ? list.length - 1
                  : null
        if (next === null || !list[next]) return
        event.preventDefault()
        list[next]!.focus()
        list[next]!.scrollIntoView?.({ block: 'nearest' })
      }}
    >
      <header className="everyone-header">
        <div>
          <h2 id="everyone-title">Reactions</h2>
          <p id="everyone-subtitle">
            {subtitle} · {total === 1 ? '1 reaction' : `${total} reactions`}
          </p>
        </div>
        <button type="button" className="everyone-close" aria-label="Close" onClick={onClose}>
          <X size={16} aria-hidden="true" />
        </button>
      </header>
      <div className="everyone-groups">
        {counters.map((counter) => {
          const name = customName(counter.emoji)
          const custom = name === null ? undefined : emoji.byName.get(name.toLowerCase())
          const removed = name !== null && emoji.supported && !custom
          const held = groups.get(counter.key)
          const group = held?.group ?? { status: 'loading' }
          const reactors =
            group.status === 'ready'
              ? [...group.reactors.filter((r) => r.you), ...group.reactors.filter((r) => !r.you)]
              : []
          return (
            <section className="everyone-group" key={counter.key}>
              <h3
                tabIndex={0}
                aria-label={[
                  spokenEmoji(counter.emoji),
                  counter.count === 1 ? '1 reaction' : `${counter.count} reactions`,
                  removed && 'removed emoji',
                ]
                  .filter(Boolean)
                  .join(', ')}
              >
                <ReactionEmoji text={counter.emoji} emoji={custom} size={20} />
                <span>{counter.count}</span>
              </h3>
              {group.status === 'ready' ? (
                <ul>
                  {reactors.map((reactor) => (
                    <li key={reactor.userId} className={reactor.left ? 'left' : undefined}>
                      {reactorName(reactor, serverName, `${reactor.name} (you)`)}
                    </li>
                  ))}
                </ul>
              ) : (
                <p className="everyone-status">
                  {group.status === 'loading'
                    ? `Loading who reacted with ${counter.emoji}…`
                    : `${counter.count} ${counter.count === 1 ? 'reaction' : 'reactions'} with ${
                        counter.emoji
                      }. Names couldn’t load.`}
                </p>
              )}
            </section>
          )
        })}
      </div>
    </dialog>
  )
}
