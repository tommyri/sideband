import { Search, Users } from 'lucide-react'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import { useTime } from '../display/time'
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type RefObject,
  type ReactNode,
  type Ref,
} from 'react'
import type { ServerView } from '../../lib/generated/ServerView'
import { errorText } from '../../lib/errors'
import { loadOlderDms } from './api'
import { dmName, dmDetail, matchesDm, dmOnline, sortedDms, unreadBadge, unreadLabel } from './model'
import './dm.css'

export function DmList({
  server,
  view,
  selected,
  opener,
  connected,
  select,
  create,
  canCreate = true,
  header,
  heading,
  label,
  hidden = false,
  inert = false,
}: {
  server: string
  view: ServerView
  selected: string | undefined
  opener?: RefObject<HTMLButtonElement | null>
  connected: boolean
  select: (id: string) => void
  create: () => void
  canCreate?: boolean
  header?: ReactNode
  heading?: Ref<HTMLHeadingElement>
  label?: string
  hidden?: boolean
  inert?: boolean
}) {
  const members = useMemo(() => new Map(view.members.map((m) => [m.id, m])), [view.members])
  const conversations = useMemo(() => sortedDms(view.directMessages), [view.directMessages])
  const [query, setQuery] = useState('')
  const filter = query.trim().toLowerCase()
  const visible = conversations.filter((dm) => matchesDm(dm, members, filter))
  const time = useTime()
  const today = new Date().setHours(0, 0, 0, 0)
  const yesterday = new Date(today)
  yesterday.setDate(yesterday.getDate() - 1)
  const scroll = useRef<HTMLDivElement>(null)
  const more = view.moreDirectMessages && connected
  const end = useRef<HTMLButtonElement>(null)
  const loading = useRef(false)
  const [error, setError] = useState('')
  const loadMore = useCallback(async () => {
    if (loading.current) return
    loading.current = true
    setError('')
    try {
      await loadOlderDms(server, view.ownUserId)
    } catch (e) {
      setError(errorText(e))
    } finally {
      loading.current = false
    }
  }, [server, view.ownUserId])
  // The Welcome lists the newest 100 conversations; the next page loads when
  // the end of the list scrolls into view. A new observer per page reports
  // at once if the end is still in view.
  useEffect(() => {
    const target = end.current
    if (!more || !target || hidden || error) return
    if (filter) {
      // Search through older pages even when the matching rows fill the viewport.
      const timer = window.setTimeout(() => void loadMore(), 180)
      return () => window.clearTimeout(timer)
    }
    if (typeof IntersectionObserver === 'undefined') return
    const observer = new IntersectionObserver((entries) => {
      if (entries.some((entry) => entry.isIntersecting)) void loadMore()
    })
    observer.observe(target)
    return () => observer.disconnect()
  }, [more, conversations.length, loadMore, filter, hidden, error])
  return (
    <section className="dm-list" aria-label="Direct messages" hidden={hidden} inert={inert}>
      <div className="dm-list-title">
        {header}
        <h1 ref={heading} tabIndex={-1}>
          Direct messages
        </h1>
      </div>
      <div className="dm-list-controls">
        <label className="dm-search">
          <Search size={18} aria-hidden="true" />
          <input
            type="search"
            aria-label="Search conversations"
            placeholder="Search conversations"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value)
              if (scroll.current) scroll.current.scrollTop = 0
            }}
          />
        </label>
        <button
          className="button primary"
          disabled={!connected || !canCreate}
          onClick={create}
          aria-label="New direct message"
        >
          New message
        </button>
      </div>
      <div className="dm-recent" ref={scroll}>
        {visible.length > 0 && <h2>{filter ? 'Matches' : 'Recent'}</h2>}
        {!visible.length &&
          !more &&
          (filter ? (
            <p className="dm-empty">No matching conversations.</p>
          ) : (
            <div className="dm-empty">
              <h2>No messages yet</h2>
              <p>Start a conversation on {label ?? 'this server'}.</p>
            </div>
          ))}
        {visible.map((dm) => {
          const name = dmName(dm, members, view.ownUserId)
          const online = dmOnline(dm, members, view.ownUserId)
          const direct =
            dm.kind === 4
              ? members.get(dm.memberIds.find((id) => id !== view.ownUserId) ?? '')
              : undefined
          const count = dm.unreadCount
          const open = `Open ${dm.kind === 5 ? 'group' : 'direct'} message ${name}`
          const at = dm.lastActivity
          return (
            <button
              key={dm.id}
              className="dm-item"
              aria-label={count ? `${open}, ${unreadLabel(count)}` : open}
              aria-description={[
                online ? 'Participant online' : 'Participants offline',
                dm.mentions ? `${dm.mentions} mentions` : '',
                count === null && dm.unread ? 'Unread messages' : '',
              ]
                .filter(Boolean)
                .join(', ')}
              aria-current={selected === dm.id ? 'page' : undefined}
              onClick={(event) => {
                if (opener) opener.current = event.currentTarget
                select(dm.id)
              }}
            >
              {direct ? (
                <ParticipantAvatar
                  server={server}
                  user={direct.id}
                  name={name}
                  avatar={direct.avatarId}
                />
              ) : (
                <span className="dm-group">
                  <Users size={20} aria-hidden="true" />
                </span>
              )}
              <span
                className="sr-only"
                aria-label={online ? 'Participant online' : 'Participants offline'}
              />
              <span className="dm-name">{name}</span>
              <small>
                {dm.kind === 5 ? 'Group · ' : ''}
                {dmDetail(dm, members, view.ownUserId)}
              </small>
              <time title={time.dateTime.format(at)}>
                {at >= today
                  ? time.clock.format(at)
                  : at >= yesterday.getTime()
                    ? 'Yesterday'
                    : time.addedOn(at)}
              </time>
              {count === null && dm.unread && (
                <span className="unread-marker" aria-label="Unread messages" />
              )}
              {count !== null && count > 0 && (
                <span className="unread-count" aria-label={unreadLabel(count)}>
                  {unreadBadge(count)}
                </span>
              )}
              {dm.mentions > 0 && (
                <span className="sr-only" aria-label={`${dm.mentions} mentions`} />
              )}
            </button>
          )
        })}
        {more && (
          <button ref={end} className="dm-more" onClick={() => void loadMore()}>
            Load older conversations
          </button>
        )}
        {error && (
          <p className="dm-empty" role="alert">
            {error}
          </p>
        )}
      </div>
    </section>
  )
}
