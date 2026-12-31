import { Pin, X } from 'lucide-react'
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { PinnedMessages } from '../../lib/generated/PinnedMessages'
import type { ServerView } from '../../lib/generated/ServerView'
import { onConversationChange } from '../../lib/view-revisions'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import { AppCard } from '../chat/AppCard'
import { chatAction, errorText, onChatEvent, pinnedMessages } from '../chat/api'
import { GifMedia } from '../chat/GifMedia'
import { MessageFiles } from '../chat/MessageFiles'
import { MessageText } from '../chat/MessageText'
import { dayLabel } from '../chat/model'
import { draftKey, navigateMessage } from '../chat/navigation'
import { canonicalId, messageLink } from '../chat/rich-model'
import { useTime } from '../display/time'
import { useEmojiSet } from '../emoji/useEmojiSet'
import './pins.css'

type PinState = { phase: 'loading' } | { phase: 'failed' } | ({ phase: 'ready' } & PinnedMessages)

/** What is pinned in one channel. Mount it again for another channel. */
export function PinsPanel({
  server,
  channel,
  view,
  selected,
  onJump,
}: {
  server: string
  channel: string
  view: ServerView
  /** The message last opened from here. */
  selected?: string
  onJump: (message: string) => void
}) {
  const time = useTime()
  const emoji = useEmojiSet(server)
  const members = useMemo(
    () => new Map(view.members.map((m) => [canonicalId(m.id) ?? m.id, m])),
    [view.members],
  )
  const [state, setState] = useState<PinState>({ phase: 'loading' })
  const [error, setError] = useState('')
  const [unpinning, setUnpinning] = useState<string | null>(null)
  const panel = useRef<HTMLDivElement>(null)
  const reload = useRef<() => void>(() => {})
  // Where focus goes once the card that holds it is gone.
  const removed = useRef<number | null>(null)

  useEffect(() => {
    let alive = true
    let running = false
    let dirty = false
    // Only an edit or removal of one of these changes the list.
    let listed = new Set<string>()
    async function update() {
      dirty = true
      if (running) return
      running = true
      while (dirty && alive) {
        dirty = false
        try {
          const next = await pinnedMessages(server, channel)
          // A change while this ran can be missing from it.
          if (!alive || dirty) continue
          listed = new Set(next.pins.map((pin) => pin.message.id))
          setError('')
          setState({ phase: 'ready', ...next })
        } catch {
          // What was listed may no longer be there to read.
          if (!alive || dirty) continue
          setError('')
          setState({ phase: 'failed' })
        }
      }
      running = false
    }
    reload.current = () => void update()
    const stop = onChatEvent(({ serverId, event }) => {
      if (serverId !== server) return
      if (
        (event.kind === 'pinsChanged' && event.channel === channel) ||
        (event.kind === 'messageRevised' && (running || listed.has(event.message))) ||
        ['resynced', 'channelsChanged', 'connection'].includes(event.kind)
      )
        void update()
    })
    const stopViews = onConversationChange((id, changed, revoked) => {
      if (id !== server || (changed !== undefined && changed !== channel)) return
      if (revoked) setState({ phase: 'loading' })
      // New messages change the conversation too, and leave the pins as they are.
      if (revoked || changed === undefined) void update()
    })
    void update()
    return () => {
      alive = false
      stop()
      stopViews()
    }
  }, [server, channel])

  const ready = state.phase === 'ready'
  // Back from a message: the list opens again where it was left.
  const returned = useRef(false)
  useLayoutEffect(() => {
    if (!ready || returned.current) return
    returned.current = true
    const last = panel.current?.querySelector<HTMLElement>('button[aria-current]')
    const focused = document.activeElement
    if (last && (focused === document.body || focused?.closest('.workspace-panel-heading')))
      last.focus()
  }, [ready])
  useLayoutEffect(() => {
    if (removed.current === null || unpinning) return
    const index = removed.current
    removed.current = null
    if (document.activeElement !== document.body) return
    const jumps = panel.current?.querySelectorAll<HTMLElement>('.pin-jump')
    const next = jumps?.[Math.min(index, jumps.length - 1)]
    ;(next ?? panel.current)?.focus()
  }, [unpinning, state])

  async function unpin(message: string, index: number) {
    if (unpinning) return
    setUnpinning(message)
    setError('')
    try {
      await chatAction(server, { kind: 'unpin', message })
      removed.current = index
      setState((current) =>
        current.phase === 'ready'
          ? { ...current, pins: current.pins.filter((pin) => pin.message.id !== message) }
          : current,
      )
      reload.current()
    } catch (e) {
      setError(errorText(e))
    } finally {
      setUnpinning(null)
    }
  }

  return (
    <div className="pins" ref={panel} tabIndex={-1} aria-label="Pinned messages" role="region">
      {error && <p role="alert">{error}</p>}
      {state.phase === 'failed' ? (
        <>
          <p role="alert">Pinned messages couldn’t be loaded.</p>
          <button
            className="button secondary"
            onClick={() => {
              setState({ phase: 'loading' })
              reload.current()
            }}
          >
            Try again
          </button>
        </>
      ) : state.phase === 'loading' ? (
        <p role="status">Loading pinned messages…</p>
      ) : state.pins.length === 0 ? (
        <div className="pins-empty">
          <Pin size={36} aria-hidden="true" />
          <h3>No pinned messages yet</h3>
          {state.canManage && (
            <p>
              Pin server addresses, house rules or anything the group keeps asking for. Open a
              message’s menu and choose Pin message.
            </p>
          )}
        </div>
      ) : (
        <>
          <p role="status">
            {state.pins.length === 1
              ? '1 pinned message'
              : `${state.pins.length} pinned messages · Newest pin first`}
          </p>
          <ol className="pins-list">
            {state.pins.map(({ message, pinnedBy }, index) => {
              const author = message.authorName || message.username || 'Unknown author'
              const conversation = draftKey(server, view.ownUserId ?? '', channel)
              return (
                <li key={message.id} className="pin">
                  <header>
                    <span className="pin-avatar">
                      <ParticipantAvatar
                        server={server}
                        name={author}
                        user={message.authorId ?? author}
                      />
                    </span>
                    <span className="pin-author">
                      <strong>{author}</strong>
                      {message.app && <span className="app-tag">APP</span>}
                      <time
                        dateTime={new Date(message.createdAt).toISOString()}
                        title={time.dateTime.format(message.createdAt)}
                      >
                        {dayLabel(message.createdAt, time.date)} ·{' '}
                        {time.clock.format(message.createdAt)}
                      </time>
                    </span>
                    {state.canManage && (
                      <button
                        type="button"
                        className="pin-remove"
                        aria-label={`Unpin message by ${author}`}
                        title="Unpin message"
                        disabled={!!unpinning}
                        onClick={() => void unpin(message.id, index)}
                      >
                        <X size={16} aria-hidden="true" />
                      </button>
                    )}
                  </header>
                  {message.card ? (
                    <AppCard
                      server={server}
                      message={message.id}
                      author={author}
                      parts={message.card}
                      group={message.group}
                    />
                  ) : (
                    <div className="chat-body">
                      <MessageText
                        place={{ server, conversation, message: message.id }}
                        previews={message.previews}
                        content={message.content}
                        members={members}
                        own={view.ownUserId}
                        refs={message.emojiRefs}
                        byId={emoji.byId}
                      />
                      {message.editedAt !== null && <small> (edited)</small>}
                    </div>
                  )}
                  {message.gifId && (
                    <GifMedia
                      server={server}
                      id={message.gifId}
                      identity={JSON.stringify(['pin', conversation, message.id])}
                    />
                  )}
                  <MessageFiles
                    conversation={conversation}
                    server={server}
                    message={message.id}
                    attachments={message.attachments}
                    previews={message.previews}
                    content={message.card ? '' : message.content}
                  />
                  <footer>
                    <span>{pinnedBy && `Pinned by ${pinnedBy}`}</span>
                    <button
                      type="button"
                      className="pin-jump"
                      aria-label={`Jump to message by ${author}`}
                      aria-current={selected === message.id || undefined}
                      onClick={() => {
                        try {
                          navigateMessage(messageLink(server, channel, message.id))
                          onJump(message.id)
                        } catch (e) {
                          setError(errorText(e))
                        }
                      }}
                    >
                      Jump to message
                    </button>
                  </footer>
                </li>
              )
            })}
          </ol>
        </>
      )}
    </div>
  )
}
