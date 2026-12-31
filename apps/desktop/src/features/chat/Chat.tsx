import { GifMedia } from './GifMedia'
import { MemberPhoto } from '../profile/MemberPhoto'
import { PostingNotice } from '../channels/PostingNotice'
import { BackupReminder } from '../profile/backup/BackupReminder'
import { messageDelivered } from '../profile/backup/reminder'
import type { usePostingStatus } from '../channels/usePostingStatus'
import { useTime } from '../display/time'
import { Ellipsis, Pin, Reply, SmilePlus } from 'lucide-react'
import { ActionMenu } from '../../components/ActionMenu'
import { AppCard } from './AppCard'
import { AppIcon } from '../apps/AppIcon'
import { AppPost } from '../apps/AppPost'
import { usePosted } from '../apps/installed'
import { TopicStrip } from '../topics/TopicStrip'
import { useFollowed } from '../topics/follows'
import { MessageFiles } from './MessageFiles'
import { ViewerOpen } from './viewer-frame'
import { MessageText } from './MessageText'
import { canonicalId, messageLink } from './rich-model'
import {
  draftKey,
  focusComposer as focusComposerIn,
  markReplyUnavailable,
  replyPreview,
  updateDraft,
  useChatDraft,
  useChatNavigation,
} from './navigation'
import { discardEdit, openEdit, setEditAside, useOpenEdit } from './edits'
import { useNewLine } from './useNewLine'
import { useTyping } from './useTyping'
import { useVoiceStore } from '../voice/store'
import {
  type ReactNode,
  type RefObject,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from 'react'
import { elementScroll, useVirtualizer } from '@tanstack/react-virtual'
import type { BridgeAbout } from '../../lib/generated/BridgeAbout'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
import { chatAction, errorText, messageContext, replyIsMissing } from './api'
import { useChat } from './useChat'
import {
  afterTrim,
  atBottom,
  canEdit,
  day,
  dayLabel,
  grouped,
  iconTone,
  keptTop,
  scrolledUp,
} from './model'
import { Composer } from './Composer'
import { copyWithEmojiNames } from './copy'
import { useEmojiSet } from '../emoji/useEmojiSet'
import { useChatReactions } from '../reactions/useChatReactions'
import { useAppStore } from '../../store/app-store'
import { serverName } from '../../lib/serverName'
import './chat.css'

// Only the current voice visit holds this anchor. The native cache still
// owns the messages, including edits and removals while the panel was hidden.
export type ReadingPosition = { id: string; offset: number }
const empty: BridgeMessage[] = []
export function Chat({
  server,
  channel,
  name,
  connected,
  acceptingSends = connected,
  posting,
  direct = false,
  pins = false,
  slowMode = false,
  place = name,
  ownConversation = false,
  position,
  drawAbout,
  write,
}: {
  server: string
  channel: string
  name: string
  connected: boolean
  acceptingSends?: boolean
  posting?: ReturnType<typeof usePostingStatus>
  direct?: boolean
  /** Messages can be pinned here. */
  pins?: boolean
  slowMode?: boolean
  /** The conversation in copy, such as “#general” or a DM's name. */
  place?: string
  /** The member's direct message with themselves. */
  ownConversation?: boolean
  position?: RefObject<ReadingPosition | null>
  /** Draws what a message is about, in the chat beside an app. */
  drawAbout?: (about: BridgeAbout) => ReactNode
  /** What the empty message box says. */
  write?: string
}) {
  const time = useTime()
  const held = useRef<string | null>(null)
  const { view, error, setError, loading, hasOlder, load, loadNewer, show, refresh } = useChat(
    server,
    channel,
    position,
    held,
  )
  // After a jump the view is the run around the target, which may not reach
  // the newest message: newer pages then load below it.
  const latest = view?.latest ?? true
  const messages = view?.messages ?? empty
  const serverView = useVoiceStore((s) => s.views[server])
  const own = view?.ownUserId ?? serverView?.ownUserId ?? null
  const topics = useMemo(() => messages.some((message) => message.topic), [messages])
  const follows = useFollowed(server, own, connected && topics)
  const members = useMemo(
    () => new Map((serverView?.members ?? []).map((m) => [canonicalId(m.id) ?? m.id, m])),
    [serverView?.members],
  )
  // Emoji belong to the server the conversation is on (#78).
  const emojiSet = useEmojiSet(server)
  const summary = useAppStore((s) => s.servers.find((entry) => entry.id === server))
  const draftId = draftKey(server, own ?? '', channel)
  const typing = useTyping(server, channel, own)
  const navigation = useChatNavigation((s) => s.request)
  const [pendingJump, setPendingJump] = useState<string | null>(null)
  const [focusedMessage, setFocusedMessage] = useState<string | null>(null)
  const scroll = useRef<HTMLDivElement>(null)
  const opened = useRef(false)
  const readSent = useRef<string | null>(null)
  const readBusy = useRef(false)
  const [bottom, setBottom] = useState(true)
  const [viewing, setViewing] = useState(false)
  const editing = useOpenEdit(draftId)
  const reply = useChatDraft(draftId, (draft) => draft.reply)
  const sending = useChatDraft(draftId, (draft) => draft.sending)
  const [deleting, setDeleting] = useState<string | null>(null)
  const [deleteBusy, setDeleteBusy] = useState(false)
  const cancelDelete = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    if (deleting) cancelDelete.current?.focus()
  }, [deleting])
  const [notice, setNotice] = useState('')
  // The message itself shows the change, so only screen readers hear about it.
  const [spoken, setSpoken] = useState('')
  // Where the reader was, kept for the next change of the shown run. `end`
  // means they follow the newest messages. A run that does not reach those
  // (after a reconnect, until catch-up) has no such end: whoever was
  // following still is, until they scroll up from `top`.
  //
  // Being away from the bottom does not mean they scrolled up. A card can make
  // the list taller before the browser reports the list's own last move. That
  // can be a move the browser made because the list's `height` changed.
  const reading = useRef({
    messages: empty,
    latest: true,
    row: null as string | null,
    end: true,
    top: 0,
    height: 0,
  })
  const getItemKey = useCallback((index: number) => messages[index]!.id, [messages])
  // This app does not enable React Compiler; keep the mutable virtualizer local.
  // eslint-disable-next-line react-hooks/incompatible-library
  const virtual = useVirtualizer({
    count: messages.length,
    getScrollElement: () => scroll.current,
    getItemKey,
    estimateSize: () => 120,
    overscan: 6,
    anchorTo: 'end',
    // Loading newer pages below a jumped-to message must not scroll past them.
    // Nor may a new message, while the reader looks at a picture from this one.
    followOnAppend: latest && !viewing,
    scrollEndThreshold: 8,
    // The list's own moves are not the reader scrolling up. Whatever takes the
    // reader away from the newest message says so itself (`scrollToRow`). Rows
    // are also measured, and the list moved, before the reader's own scroll is
    // noted: that one must still count.
    scrollToFn: (offset, options, instance) => {
      const element = scroll.current
      const left = element && scrolledUp(element, reading.current) && !atBottom(element)
      elementScroll(offset, options, instance)
      if (element && !left) {
        reading.current.top = element.scrollTop
        reading.current.height = element.clientHeight
      }
    },
  })
  // Every measured row draws the list again. Note a shorter list here, before
  // the next card makes it longer and hides why the browser moved it.
  useLayoutEffect(() => {
    const element = scroll.current
    if (!element) return
    reading.current.top = keptTop(element, reading.current)
    reading.current.height = element.clientHeight
  })
  const posted = usePosted(server)
  const byId = useMemo(() => new Map(messages.map((m) => [m.id, m])), [messages])
  const parent = reply ? byId.get(reply.id) : undefined
  const target = editing
    ? { kind: 'edit' as const, message: editing }
    : reply
      ? { kind: 'reply' as const, message: !reply.deleted && parent ? replyPreview(parent) : reply }
      : null
  const parentId = reply?.id
  const parentDeleted = !!parent?.deleted
  const parentLoaded = !!parent
  const unavailable = !!reply?.deleted
  useEffect(() => {
    if (!parentId || unavailable) return
    if (parentDeleted) {
      markReplyUnavailable(draftId, parentId)
      return
    }
    if (!connected || loading || parentLoaded) return
    // An older parent may be outside the visible page. Check its authorized
    // history window without switching the conversation to that window.
    let active = true
    void replyIsMissing(server, channel, parentId).then((missing) => {
      if (active && missing) markReplyUnavailable(draftId, parentId)
    })
    return () => {
      active = false
    }
  }, [
    draftId,
    parentId,
    parentDeleted,
    parentLoaded,
    unavailable,
    connected,
    loading,
    server,
    channel,
  ])
  const noteReading = useCallback(
    (end: boolean, top: number) => {
      const item = virtual.getVirtualItemForOffset(virtual.scrollOffset ?? 0)
      const row = item ? String(item.key) : null
      reading.current = {
        messages,
        latest,
        row,
        end,
        top,
        height: scroll.current?.clientHeight ?? 0,
      }
      held.current = end ? null : row
    },
    [messages, latest, virtual],
  )
  const scrollToRow = useCallback(
    (index: number, options: Parameters<typeof virtual.scrollToIndex>[1]) => {
      const element = scroll.current
      const from = { top: element?.scrollTop ?? 0, height: element?.clientHeight ?? 0 }
      virtual.scrollToIndex(index, options)
      if (element && scrolledUp(element, from)) reading.current.end = false
    },
    [virtual],
  )
  useLayoutEffect(() => {
    const before = reading.current
    const following = before.end && !pendingJump && !position?.current
    let move: ReturnType<typeof afterTrim> = null
    if (before.messages !== messages && latest && !pendingJump) {
      move =
        following && !before.latest
          ? 'end'
          : afterTrim(before.messages, messages, before.row, before.end)
      // The virtualizer follows a new message only from the bottom, which a
      // card drawn just before it can have pushed down.
      if (
        !move &&
        !viewing &&
        following &&
        scroll.current &&
        before.messages.at(-1)?.id !== messages.at(-1)?.id &&
        !scrolledUp(scroll.current, before) &&
        !atBottom(scroll.current)
      )
        move = 'end'
      if (move === 'end') {
        virtual.scrollToEnd()
        setBottom(true)
      } else if (move === 'start') {
        virtual.scrollToIndex(0, { align: 'start' })
        setBottom(false)
      } else if ((!before.latest || viewing) && scroll.current) setBottom(atBottom(scroll.current))
    }
    const element = scroll.current
    noteReading(
      move === 'end' ||
        (latest
          ? !element || atBottom(element) || (following && !viewing && !scrolledUp(element, before))
          : following),
      element?.scrollTop ?? 0,
    )
  }, [messages, latest, pendingJump, position, virtual, noteReading, viewing])
  const firstNew = useNewLine({
    messages,
    own,
    lastRead: view?.lastRead,
    latest,
    settled: connected && !loading,
    viewing,
    scroll,
    reading,
  })
  useLayoutEffect(() => {
    if (view && !opened.current) {
      opened.current = true
      const anchor = position?.current
      const index = anchor ? view.messages.findIndex((m) => m.id === anchor.id) : -1
      if (index >= 0 && anchor) {
        // Let the list measure the surrounding rows before applying the
        // saved offset. An immediate scrollBy cancels index correction.
        scrollToRow(index, {
          align: 'start',
          onSettled: (reached) => {
            if (reached && anchor.offset) virtual.scrollBy(anchor.offset)
          },
        })
        setBottom(false)
      } else virtual.scrollToEnd()
    }
  }, [view, virtual, position, scrollToRow])
  useEffect(() => {
    const element = scroll.current
    if (!element) return
    const observer = new ResizeObserver(() => {
      // The message box takes room from the list as it grows, for example to
      // edit a message. Whoever follows the newest messages still does.
      const { end, latest } = reading.current
      if (end && latest) {
        if (atBottom(element)) {
          reading.current.top = element.scrollTop
          reading.current.height = element.clientHeight
        } else if (!scrolledUp(element, reading.current)) virtual.scrollToEnd()
      }
      setBottom(atBottom(element))
    })
    observer.observe(element)
    return () => observer.disconnect()
  }, [virtual])
  // Read only what is actually visible in the foreground at the latest edge.
  // A delayed ack must not suppress the next message arriving while it is pending.
  const markRead = useCallback(async () => {
    const last = [...messages].reverse().find((m) => !m.deleted)?.id
    if (
      !connected ||
      !latest ||
      !last ||
      !scroll.current ||
      !atBottom(scroll.current) ||
      !document.hasFocus() ||
      document.visibilityState !== 'visible' ||
      readBusy.current ||
      last === readSent.current ||
      (view?.lastRead && last <= view.lastRead)
    )
      return
    readBusy.current = true
    try {
      await chatAction(server, { kind: 'read', channel, message: last })
      readSent.current = last
    } catch (e) {
      setError(errorText(e))
    } finally {
      readBusy.current = false
    }
  }, [messages, connected, latest, server, channel, view?.lastRead, setError])
  useEffect(() => {
    const timer = window.setInterval(() => {
      void markRead()
    }, 1000)
    window.addEventListener('focus', markRead)
    document.addEventListener('visibilitychange', markRead)
    return () => {
      clearInterval(timer)
      window.removeEventListener('focus', markRead)
      document.removeEventListener('visibilitychange', markRead)
    }
  }, [markRead])
  const focusComposer = () => focusComposerIn(scroll.current?.closest('.chat'))
  const focusMessage = useCallback(
    (id: string) => {
      const index = messages.findIndex((m) => m.id === id)
      if (index < 0) return
      setFocusedMessage(id)
      scrollToRow(index, { align: 'auto' })
      let tries = 0
      const focus = () => {
        if (!scroll.current) return
        const row = scroll.current.querySelector<HTMLElement>(`[data-message-id="${id}"]`)
        if (row) row.focus({ preventScroll: true })
        else if (++tries < 10) requestAnimationFrame(focus)
      }
      requestAnimationFrame(focus)
    },
    [messages, scrollToRow],
  )
  const jump = useCallback(
    async (id: string) => {
      setPendingJump(id)
      if (messages.some((m) => m.id === id)) return
      try {
        await messageContext(server, channel, id)
        // Show the run around the target, not the newest run.
        await show(id)
      } catch (e) {
        setError(errorText(e))
        setPendingJump(null)
      }
    },
    [messages, server, channel, show, setError],
  )
  const toLatest = () => {
    reading.current.end = true
    held.current = null
    void show(null).then(() => {
      virtual.scrollToEnd()
      setBottom(true)
    })
  }
  useEffect(() => {
    if (navigation?.server === server && navigation.channel === channel)
      void jump(navigation.message)
    // A navigation request is consumed once, not again for each cache refresh.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [navigation?.sequence, server, channel])
  useLayoutEffect(() => {
    if (pendingJump && byId.has(pendingJump)) {
      focusMessage(pendingJump)
      setBottom(false)
      setPendingJump(null)
      setNotice('Message loaded. Press Escape to return to the composer.')
    }
  }, [pendingJump, byId, focusMessage])
  const copy = (value: string, label: string) =>
    void navigator.clipboard.writeText(value).then(
      () => setNotice(`${label} copied.`),
      (e) => setError(errorText(e)),
    )
  const remove = async () => {
    if (!deleting || deleteBusy) return
    setDeleteBusy(true)
    try {
      await chatAction(server, { kind: 'delete', message: deleting })
      setDeleting(null)
      discardEdit(draftId, deleting)
      await refresh()
      focusComposer()
    } catch (e) {
      setError(errorText(e))
    } finally {
      setDeleteBusy(false)
    }
  }
  const pin = async ({ id, pinned }: BridgeMessage) => {
    try {
      await chatAction(server, { kind: pinned ? 'unpin' : 'pin', message: id })
      setSpoken(pinned ? 'Message unpinned.' : 'Message pinned.')
    } catch (e) {
      setError(errorText(e))
    }
  }
  const timedOut = !!posting?.timeoutUntil
  const cannotPost = timedOut && !direct
  const slowWait =
    slowMode && !view?.canManage && target?.kind !== 'edit' ? posting?.slowUntil : null
  // Another device can send as the same member. Only reread the deadline for
  // that member's new post, not on every incoming message in a busy channel.
  const lastOwn = useMemo(() => {
    if (!slowMode || view?.canManage || !latest) return
    for (let i = messages.length - 1; i >= 0; i--) {
      const message = messages[i]!
      if (message.authorId === own) return message.id
    }
  }, [slowMode, view?.canManage, latest, messages, own])
  const checkWait = posting?.refresh
  useEffect(() => {
    if (lastOwn) checkWait?.()
  }, [lastOwn, checkWait])
  const reactions = useChatReactions({
    server,
    serverName: summary ? serverName(summary) : 'This server',
    place,
    view: timedOut && view ? { ...view, canReact: false } : view,
    messages,
    own,
    emoji: emojiSet,
    refresh,
  })
  return (
    <section className="chat" aria-label={`Messages in ${name}`}>
      {(loading || hasOlder || !bottom || !latest) && (
        <div className="chat-history-tools">
          {loading ? (
            <span role="status">Loading messages…</span>
          ) : (
            hasOlder && (
              <button disabled={!connected} onClick={() => void load(messages[0]?.id ?? null)}>
                Load older messages
              </button>
            )
          )}
          {(!bottom || !latest) && <button onClick={toLatest}>Jump to latest</button>}
        </div>
      )}
      {error && (
        <div role="alert">
          {error}{' '}
          <button
            className="button secondary"
            onClick={() => void load(null)}
            disabled={loading || !connected}
          >
            Retry
          </button>
        </div>
      )}
      <p role="status" className="sr-only">
        {spoken}
      </p>
      {notice && (
        <p role="status" className="chat-notice">
          {notice}
        </p>
      )}
      <div
        className="chat-scroll"
        ref={scroll}
        tabIndex={0}
        aria-label="Message history"
        onCopy={copyWithEmojiNames}
        onKeyDown={(e) => {
          const element = e.target as HTMLElement
          if (e.key === 'Escape') {
            e.preventDefault()
            focusComposer()
            return
          }
          if (element !== e.currentTarget && element.getAttribute('role') !== 'listitem') return
          const index = messages.findIndex((m) => m.id === focusedMessage)
          const page = Math.max(1, Math.floor((scroll.current?.clientHeight ?? 120) / 120))
          const next =
            e.key === 'Home'
              ? 0
              : e.key === 'End'
                ? messages.length - 1
                : e.key === 'ArrowDown'
                  ? index + 1
                  : e.key === 'ArrowUp'
                    ? index < 0
                      ? messages.length - 1
                      : index - 1
                    : e.key === 'PageDown'
                      ? index + page
                      : e.key === 'PageUp'
                        ? index - page
                        : null
          if (next !== null && messages.length) {
            e.preventDefault()
            focusMessage(messages[Math.max(0, Math.min(messages.length - 1, next))]!.id)
          }
          if (e.key === 'Enter' && element !== e.currentTarget) {
            e.preventDefault()
            element.querySelector<HTMLButtonElement>('.chat-actions button:enabled')?.focus()
          }
        }}
        onScroll={() => {
          const element = scroll.current
          if (element) {
            const end = atBottom(element)
            const following = reading.current.end
            const top = keptTop(element, reading.current)
            if (latest) {
              const follows = end || (following && !scrolledUp(element, reading.current))
              setBottom(follows)
              // Keep the lowest place, or a slow scroll up would go unnoticed.
              noteReading(
                follows,
                follows && !end ? Math.max(top, element.scrollTop) : element.scrollTop,
              )
            } else {
              setBottom(end)
              noteReading(
                following && (end || element.scrollTop >= top - 8),
                Math.max(top, element.scrollTop),
              )
            }
          }
          if (position) {
            // The virtualizer can hear of this scroll after we do.
            const offset = element?.scrollTop ?? 0
            const row = virtual.getVirtualItemForOffset(offset)
            position.current =
              row && !reading.current.end
                ? { id: String(row.key), offset: offset - row.start }
                : null
          }
          void markRead()
        }}
      >
        {!loading &&
          !messages.length &&
          (ownConversation ? (
            <div className="dm-placeholder own-dm-empty">
              <h2>{name}</h2>
              <p>
                Only you can open this conversation on{' '}
                {summary ? serverName(summary) : 'this server'}.
              </p>
            </div>
          ) : (
            <p className="chat-empty">No messages yet. Start the conversation.</p>
          ))}
        <div
          role="list"
          aria-label="Messages"
          style={{ height: virtual.getTotalSize(), position: 'relative' }}
        >
          {virtual.getVirtualItems().map((row) => {
            const message = messages[row.index]!
            const previous = messages[row.index - 1]
            const group = grouped(previous, message)
            const next = messages[row.index + 1]
            const topic = message.deleted ? undefined : message.topic
            // Posts under one name share the row of the last one.
            const shared = topic && next?.topic?.id === topic.id && grouped(message, next)
            const strip = topic && own && (
              <TopicStrip
                key={topic.id}
                {...{ server, own, channel, place, connected, follows, topic }}
              />
            )
            const sender = message.authorId
              ? members.get(canonicalId(message.authorId) ?? message.authorId)
              : undefined
            const author = message.authorName || message.username || 'Unknown author'
            const app = message.app && !message.deleted ? posted(message) : undefined
            const original = message.replyTo ? byId.get(message.replyTo) : undefined
            const quote = original && !original.deleted ? replyPreview(original) : null
            const quotedAuthor = quote && (quote.authorName || original?.username)
            return (
              <article
                role="listitem"
                aria-posinset={row.index + 1}
                aria-setsize={messages.length}
                key={row.key}
                data-index={row.index}
                data-message-id={message.id}
                onFocus={() => setFocusedMessage(message.id)}
                ref={virtual.measureElement}
                className={`chat-message ${group ? 'grouped' : ''}`}
                tabIndex={focusedMessage === message.id ? 0 : -1}
                style={{
                  position: 'absolute',
                  top: 0,
                  left: 0,
                  width: '100%',
                  transform: `translateY(${row.start}px)`,
                }}
              >
                {(!previous || day(previous.createdAt) !== day(message.createdAt)) && (
                  <div className="chat-day">
                    {!previous && view?.start && (
                      <span className="sr-only">Beginning of conversation. </span>
                    )}
                    <time
                      dateTime={new Date(message.createdAt).toISOString()}
                      title={time.date.format(message.createdAt)}
                    >
                      {dayLabel(message.createdAt, time.date)}
                    </time>
                  </div>
                )}
                {/* Your own notes are never new to you. */}
                {row.index === firstNew && !ownConversation && (
                  <div className="chat-unread">New messages</div>
                )}
                <div className="message-content">
                  {!group && (
                    <>
                      <span
                        className="message-avatar"
                        aria-hidden="true"
                        data-app={message.app || undefined}
                        data-tone={iconTone(author)}
                      >
                        {app ? (
                          <AppIcon app={app} />
                        ) : (
                          <MemberPhoto
                            server={server}
                            user={sender?.id ?? ''}
                            avatar={sender?.avatarId ?? null}
                          >
                            {Array.from(author.trim())[0]?.toLocaleUpperCase()}
                          </MemberPhoto>
                        )}
                      </span>
                      <header>
                        <strong>{author}</strong>
                        {message.app && <span className="app-tag">APP</span>}
                        {message.test && <span className="app-tag test-tag">TEST</span>}
                        {message.username && <span>@{message.username}</span>}
                        <time dateTime={new Date(message.createdAt).toISOString()}>
                          {time.clock.format(message.createdAt)}
                        </time>
                        {message.pinned && !message.deleted && (
                          <span className="pinned-mark">
                            <Pin size={12} aria-hidden="true" />
                            Pinned
                          </span>
                        )}
                      </header>
                    </>
                  )}
                  {message.replyTo && (
                    <button className="chat-reply" onClick={() => void jump(message.replyTo!)}>
                      <span aria-hidden="true">↳</span>
                      {quotedAuthor && (
                        <>
                          <span className="sr-only">Reply to</span>{' '}
                          <strong>{quotedAuthor}</strong>{' '}
                        </>
                      )}
                      <span className="chat-reply-excerpt">
                        {quote?.content.slice(0, 100) || 'Reply to an earlier message'}
                      </span>
                    </button>
                  )}
                  {!message.deleted && message.about && drawAbout?.(message.about)}
                  {message.deleted ? (
                    <p className="chat-deleted">Message deleted</p>
                  ) : app ? (
                    <>
                      <p className="chat-card-text sr-only">{message.content}</p>
                      <AppPost
                        server={server}
                        message={message.id}
                        app={app}
                        day={message.appPost!.round}
                      >
                        <p className="chat-content">{message.content}</p>
                      </AppPost>
                    </>
                  ) : message.card ? (
                    <>
                      <p className="chat-card-text sr-only">{message.content}</p>
                      <AppCard
                        server={server}
                        message={message.id}
                        author={author}
                        parts={message.card}
                        group={message.group}
                      >
                        {strip}
                      </AppCard>
                      {message.editedAt !== null && (
                        <small className="chat-card-edited">(edited)</small>
                      )}
                    </>
                  ) : (
                    <div className="chat-body">
                      <MessageText
                        place={{ server, conversation: draftId, message: message.id }}
                        previews={message.previews}
                        content={message.content}
                        members={members}
                        own={own}
                        refs={message.emojiRefs}
                        byId={emojiSet.byId}
                      />
                      {message.editedAt !== null && <small> (edited)</small>}
                    </div>
                  )}
                  {!message.deleted && message.gifId && (
                    <GifMedia
                      server={server}
                      id={message.gifId}
                      identity={JSON.stringify([draftId, message.id])}
                      key={JSON.stringify([draftId, message.gifId])}
                    />
                  )}
                  {!message.deleted && (
                    <ViewerOpen key={draftId} value={setViewing}>
                      <MessageFiles
                        conversation={draftId}
                        server={server}
                        message={message.id}
                        attachments={message.attachments}
                        previews={message.previews}
                        content={message.card ? '' : message.content}
                      />
                    </ViewerOpen>
                  )}
                  {!message.card && !shared && strip}
                  {reactions.row(message)}
                  {!message.deleted && (
                    <div className="chat-actions">
                      {reactions.canReact && (
                        <>
                          <button
                            className="chat-add-reaction"
                            aria-label="Add reaction"
                            title="Add reaction"
                            aria-haspopup="dialog"
                            aria-expanded={reactions.pickerOpen(message.id)}
                            disabled={!connected}
                            onClick={(event) => reactions.add(message.id, event.currentTarget)}
                          >
                            <SmilePlus size={16} aria-hidden="true" />
                          </button>
                          <span className="chat-actions-divider" aria-hidden="true" />
                        </>
                      )}
                      <button
                        disabled={sending || !connected || !view?.canSend}
                        onClick={() => {
                          setEditAside(draftId)
                          updateDraft(draftId, { reply: replyPreview(message) })
                          focusComposer()
                        }}
                      >
                        <Reply size={15} aria-hidden="true" />
                        <span>Reply</span>
                      </button>
                      <ActionMenu
                        className="message-menu-trigger"
                        label="More actions"
                        returnFocus={(button) =>
                          button.closest('article')?.focus({ preventScroll: true })
                        }
                        actions={[
                          {
                            label: 'Add reaction',
                            hidden: !reactions.canReact,
                            disabled: !connected,
                            onSelect: () => {
                              const trigger = scroll.current?.querySelector<HTMLElement>(
                                `[data-message-id="${CSS.escape(message.id)}"] .message-menu-trigger`,
                              )
                              if (trigger) reactions.add(message.id, trigger)
                            },
                          },
                          {
                            label: 'Edit',
                            hidden: cannotPost || !canEdit(message, view?.ownUserId ?? null),
                            disabled: sending || !connected,
                            onSelect: () => openEdit(draftId, message),
                          },
                          {
                            label: message.pinned ? 'Unpin message' : 'Pin message',
                            hidden: !pins || !view?.canManage,
                            disabled: !connected,
                            onSelect: () => void pin(message),
                          },
                          { label: 'Copy', onSelect: () => copy(message.content, 'Message') },
                          {
                            label: 'Copy link',
                            onSelect: () =>
                              copy(messageLink(server, channel, message.id), 'Message link'),
                          },
                          { label: 'Copy ID', onSelect: () => copy(message.id, 'Message ID') },
                          {
                            label: 'Delete',
                            divider: true,
                            hidden: !(
                              (message.authorId !== null && message.authorId === view?.ownUserId) ||
                              view?.canManage
                            ),
                            disabled: !connected,
                            onSelect: () => setDeleting(message.id),
                          },
                        ]}
                      >
                        <Ellipsis size={16} aria-hidden="true" />
                      </ActionMenu>
                    </div>
                  )}
                </div>
              </article>
            )
          })}
        </div>
        {view && !latest && (
          <div className="chat-gap">
            <p>Newer messages are not loaded yet.</p>
            <button
              className="button secondary"
              disabled={loading || !connected || !messages.length}
              onClick={() => {
                // They read on from here, so catch-up must not skip ahead.
                noteReading(false, reading.current.top)
                void loadNewer(messages.at(-1)!.id)
              }}
            >
              {loading ? 'Loading messages…' : 'Load newer messages'}
            </button>
          </div>
        )}
      </div>
      {deleting && (
        <div className="chat-delete" role="group" aria-label="Confirm message deletion">
          <p>Delete this message? This cannot be undone.</p>
          <button
            className="button primary danger"
            disabled={deleteBusy || !connected}
            onClick={() => void remove()}
          >
            Delete message
          </button>
          <button
            className="button secondary"
            ref={cancelDelete}
            disabled={deleteBusy}
            onClick={() => {
              if (byId.has(deleting)) focusMessage(deleting)
              else focusComposer()
              setDeleting(null)
            }}
          >
            Cancel
          </button>
        </div>
      )}
      {typing.length > 0 && connected && (
        <p role="status" className="chat-typing">
          {typing
            .slice(0, 3)
            .map((id) => members.get(id)?.displayName || members.get(id)?.username || 'Someone')
            .join(', ')}{' '}
          {typing.length === 1 ? 'is' : 'are'} typing…
        </p>
      )}
      {connected && serverView?.ownIdentity?.profileId === 'primary' && (
        <BackupReminder conversation={draftId} returnToDraft={focusComposer} />
      )}
      <PostingNotice
        key={target?.kind === 'edit' ? 'edit' : 'post'}
        timeoutUntil={direct ? null : (posting?.timeoutUntil ?? null)}
        reason={posting?.reason ?? ''}
        slowUntil={slowWait ?? null}
      />
      <Composer
        postingBlocked={cannotPost || !!slowWait}
        onServerRefusal={posting?.refresh}
        key={draftId}
        canAttach={connected && (view?.canAttach ?? false)}
        draftIdentity={draftId}
        members={(serverView?.members ?? []).filter((m) => !m.deleted)}
        editLast={() => {
          if (cannotPost) return
          const last = [...messages].reverse().find((m) => !m.deleted && canEdit(m, own))
          if (last) openEdit(draftId, last)
        }}
        server={server}
        channel={channel}
        disabled={view ? !view.canSend : acceptingSends}
        offline={!view?.canSend || (target?.kind === 'edit' ? !connected : !acceptingSends)}
        target={target}
        drawAbout={drawAbout}
        write={write}
        cancel={() => {
          if (editing) discardEdit(draftId, editing.id)
          else updateDraft(draftId, { reply: null })
          // Sending temporarily disables the input. Refocus after it is enabled
          // unless the user has already moved to the dock or another control.
          requestAnimationFrame(() => {
            if (document.activeElement === document.body) focusComposer()
          })
        }}
        sent={() => {
          // A saved edit leaves the reader where they are.
          if (editing) return
          messageDelivered(serverView?.ownIdentity?.profileId, draftId)
          toLatest()
        }}
      />
      {reactions.layer}
    </section>
  )
}
