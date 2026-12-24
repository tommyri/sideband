import { ArrowLeft, Hash, RefreshCw, Search, SlidersHorizontal, Volume2 } from 'lucide-react'
import { useEffectEvent, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { ServerView } from '../../lib/generated/ServerView'
import type { SearchResult } from '../../lib/generated/SearchResult'
import { onConversationChange, revisions } from '../../lib/view-revisions'
import { useTime } from '../display/time'
import { searchMessages } from './api'
import { errorText, onChatEvent } from '../chat/api'
import { navigateMessage } from '../chat/navigation'
import { messageLink } from '../chat/rich-model'
import { dmName } from '../dm/model'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import './search.css'

type SearchState =
  | { phase: 'idle' | 'loading' | 'stale' }
  | { phase: 'failed' | 'invalid'; message: string }
  | { phase: 'ready'; rows: SearchResult[]; words: string; more: boolean; selected?: string }

// Without the matches whose text is no longer current. An empty list would
// claim that nothing matches, so losing the last one asks for a new search.
function withoutRevised(state: SearchState, revised: ReadonlySet<string>): SearchState {
  if (state.phase !== 'ready') return state
  const rows = state.rows.filter((row) => !revised.has(row.id))
  if (rows.length === state.rows.length) return state
  return rows.length ? { ...state, rows } : { phase: 'stale' }
}

export function SearchPanel({
  server,
  view,
  active,
  onJump,
}: {
  server: string
  view: ServerView
  active: boolean
  onJump: (channel: string) => void
}) {
  const time = useTime()
  const generation = useRef(0)
  // Messages edited or deleted while a search runs: its reply can predate them.
  const revised = useRef(new Set<string>())
  const words = useRef<HTMLInputElement>(null)
  const beforeDate = useRef<HTMLInputElement>(null)
  const scroll = useRef<HTMLDivElement>(null)
  const position = useRef(0)
  const focusResult = useRef(false)
  const [q, setQ] = useState('')
  const [channel, setChannel] = useState('')
  const [author, setAuthor] = useState('')
  const [before, setBefore] = useState('')
  const [after, setAfter] = useState('')
  const [has, setHas] = useState('')
  const [filters, setFilters] = useState(false)
  const [state, setState] = useState<SearchState>({ phase: 'idle' })
  const busy = state.phase === 'loading'
  const members = useMemo(() => new Map(view.members.map((m) => [m.id, m])), [view.members])
  const channels = useMemo(
    () =>
      new Map<string, { name: string; type: 'text' | 'voice' | 'dm' }>([
        ...view.channels
          .filter((c) => c.kind === 2 || c.roomChat)
          .map((c) => [c.id, { name: c.name, type: c.roomChat ? 'voice' : 'text' }] as const),
        ...view.directMessages.map(
          (d) => [d.id, { name: dmName(d, members, view.ownUserId), type: 'dm' }] as const,
        ),
      ]),
    [view.channels, view.directMessages, view.ownUserId, members],
  )

  // A hidden Search keeps its scroll offset and selection but must continue
  // discarding unavailable results. A revoked room must not reappear with old
  // excerpts even if the same account regains access.
  const invalidate = useEffectEvent((changedChannel?: string) => {
    if (state.phase === 'idle' || state.phase === 'stale') return
    if (
      changedChannel &&
      state.phase === 'ready' &&
      !state.rows.some((r) => r.channelId === changedChannel)
    )
      return
    generation.current++
    setState({ phase: 'stale' })
  })
  useLayoutEffect(() => {
    const requests = generation
    const stop = onChatEvent(({ serverId, event }) => {
      if (serverId !== server) return
      // A presence change also emits membersChanged. When a session has a
      // stamp, permission changes are delivered separately by view-sync.
      if (event.kind === 'membersChanged' && revisions.scoped(server)) return
      // `messagesChanged` also reports loaded history, new messages and
      // reactions, which leave the matches as they are.
      if (event.kind === 'messageRevised') {
        const { message } = event
        revised.current.add(message)
        setState((current) => withoutRevised(current, new Set([message])))
      } else if (
        ['resynced', 'membersChanged', 'channelsChanged', 'connection', 'removed'].includes(
          event.kind,
        )
      )
        invalidate()
    })
    // View revisions can revoke access before the next roster refresh.
    const stopViews = onConversationChange((id, channel, revoked) => {
      if (server === id && (revoked || channel === undefined)) invalidate(channel)
    })
    return () => {
      requests.current++
      stop()
      stopViews()
    }
  }, [server])
  useLayoutEffect(() => {
    if (active && scroll.current) scroll.current.scrollTop = position.current
    if (!active) focusResult.current = false
  }, [active])
  useLayoutEffect(() => {
    // An invalid query can also be submitted with the filters collapsed.
    if (active && state.phase === 'invalid') beforeDate.current?.focus()
    if (!focusResult.current || state.phase === 'loading') return
    focusResult.current = false
    if (!active || state.phase !== 'ready' || !scroll.current) return
    const focused = document.activeElement
    if (focused !== document.body && !scroll.current.contains(focused)) return
    scroll.current
      .querySelector<HTMLButtonElement>('.search-results button')
      ?.focus({ preventScroll: true })
  }, [active, state])

  const previous = useRef(channels)
  useLayoutEffect(() => {
    for (const id of previous.current.keys()) {
      if (!channels.has(id)) invalidate(id)
    }
    previous.current = channels
  }, [channels])
  if (channel && !channels.has(channel)) setChannel('')
  if (author && !members.has(author)) setAuthor('')

  async function search() {
    if (!q.trim() || busy) return
    if (after && before && after >= before) {
      setFilters(true)
      setState({ phase: 'invalid', message: 'After must be earlier than before.' })
      return
    }
    focusResult.current = true
    const revision = ++generation.current
    revised.current.clear()
    setState({ phase: 'loading' })
    try {
      const result = await searchMessages(server, {
        q,
        channel: channel || null,
        from: author || null,
        has: has || null,
        before: before ? Date.parse(before + 'T00:00:00Z') : null,
        after: after ? Date.parse(after + 'T00:00:00Z') : null,
      })
      if (revision !== generation.current) return
      setFilters(false)
      position.current = 0
      if (scroll.current) scroll.current.scrollTop = 0
      setState(
        withoutRevised(
          {
            phase: 'ready',
            rows: result.filter((row) => channels.has(row.channelId)),
            words: q,
            more: result.length === 50,
          },
          revised.current,
        ),
      )
    } catch (e) {
      if (revision === generation.current) setState({ phase: 'failed', message: errorText(e) })
    }
  }

  if (!active) return null
  return (
    <div
      className="workspace-search"
      ref={scroll}
      onScroll={(event) => {
        if (active) position.current = event.currentTarget.scrollTop
      }}
    >
      <p>This server · Visible conversations</p>
      <form
        onChange={() => {
          // The next edit supersedes a request still in flight.
          if (busy || state.phase === 'invalid') {
            generation.current++
            setState({ phase: 'idle' })
          }
        }}
        onSubmit={(event) => {
          event.preventDefault()
          void search()
        }}
      >
        <div className="search-query">
          <div className="search-words">
            <button
              type="submit"
              disabled={busy || !q.trim()}
              aria-label={filters ? 'Submit search' : 'Search'}
              title="Search"
            >
              <Search size={18} />
            </button>
            <input
              ref={words}
              required
              maxLength={256}
              value={q}
              aria-label="Search words"
              onChange={(event) => setQ(event.target.value)}
              placeholder="Find a conversation…"
            />
          </div>
          <button
            className="search-options"
            type="button"
            aria-expanded={filters}
            aria-label="Search filters"
            title="Search filters"
            aria-controls="search-filters"
            data-filtered={!!(channel || author || after || before || has) || undefined}
            onClick={() => setFilters(!filters)}
          >
            <SlidersHorizontal size={19} />
          </button>
        </div>
        <div className="search-filters" id="search-filters" hidden={!filters}>
          <label>
            Channel
            <select value={channel} onChange={(e) => setChannel(e.target.value)}>
              <option value="">All conversations</option>
              {[...channels].map(([id, item]) => (
                <option key={id} value={id}>
                  {item.type === 'voice' ? 'Voice · ' : item.type === 'text' ? '#' : ''}
                  {item.name}
                </option>
              ))}
            </select>
          </label>
          <label>
            From
            <select value={author} onChange={(e) => setAuthor(e.target.value)}>
              <option value="">Anyone</option>
              {view.members.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.displayName || m.username}
                </option>
              ))}
            </select>
          </label>
          <label>
            After (UTC)
            <input type="date" value={after} onChange={(e) => setAfter(e.target.value)} />
          </label>
          <label>
            Before (UTC)
            <input
              ref={beforeDate}
              type="date"
              aria-invalid={state.phase === 'invalid' || undefined}
              value={before}
              onChange={(e) => setBefore(e.target.value)}
            />
          </label>
          <label>
            Contains
            <select value={has} onChange={(e) => setHas(e.target.value)}>
              <option value="">Any content</option>
              <option value="link">Link</option>
              <option value="file">File</option>
              <option value="image">Image</option>
            </select>
          </label>
          <button className="button primary" disabled={busy || !q.trim()}>
            Search
          </button>
        </div>
      </form>
      {state.phase === 'failed' || state.phase === 'invalid' ? (
        <p role="alert">{state.message}</p>
      ) : (
        <p
          role="status"
          data-centered={busy || (state.phase === 'ready' && !state.rows.length) || undefined}
        >
          {busy && 'Searching…'}
          {state.phase === 'idle' &&
            'Newest matches first. Search words are matched together. Dates use UTC.'}
          {state.phase === 'stale' &&
            'Messages or access changed. Search again for current results.'}
          {state.phase === 'ready' &&
            (state.rows.length === 0
              ? 'No results for “' + state.words + '”'
              : state.more
                ? 'Newest ' + state.rows.length + ' results. Narrow your filters to find more.'
                : state.rows.length +
                  (state.rows.length === 1 ? ' result' : ' results') +
                  ' · Newest first')}
        </p>
      )}
      {(state.phase === 'failed' || state.phase === 'stale') && (
        <button className="button secondary" disabled={!q.trim()} onClick={() => void search()}>
          <RefreshCw size={16} />
          Try again
        </button>
      )}
      {state.phase === 'ready' && !state.rows.length && (
        <button className="button secondary" onClick={() => words.current?.focus()}>
          <ArrowLeft size={16} />
          Edit search
        </button>
      )}
      {!filters && state.phase === 'ready' && (
        <ol className="search-results">
          {state.rows.map((row) => {
            const conversation = channels.get(row.channelId)
            if (!conversation) return null
            const date = Number(row.createdAt)
            return (
              <li key={row.id}>
                <button
                  aria-current={state.selected === row.id || undefined}
                  aria-label={'Jump to message by ' + row.authorName}
                  aria-description={
                    conversation.name +
                    ' · ' +
                    time.dateTime.format(date) +
                    ' · ' +
                    row.excerpt.replaceAll('\u0001', '').replaceAll('\u0002', '')
                  }
                  onClick={() => {
                    try {
                      navigateMessage(messageLink(server, row.channelId, row.id))
                      setState((current) =>
                        current.phase === 'ready' ? { ...current, selected: row.id } : current,
                      )
                      onJump(row.channelId)
                    } catch (e) {
                      setState({ phase: 'failed', message: errorText(e) })
                    }
                  }}
                >
                  <span className="search-channel">
                    {conversation.type === 'voice' ? (
                      <Volume2 size={16} />
                    ) : conversation.type === 'text' ? (
                      <Hash size={16} />
                    ) : null}
                    {conversation.name}
                  </span>
                  <span className="search-result-avatar">
                    <ParticipantAvatar
                      server={server}
                      name={row.authorName}
                      user={row.authorId ?? row.authorName}
                    />
                  </span>
                  <span className="search-meta">
                    <strong>{row.authorName}</strong>
                    <time title={time.dateTime.format(date)}>
                      {time.addedOn(date)} · {time.clock.format(date)}
                    </time>
                  </span>
                  <span className="search-excerpt">
                    {row.excerpt
                      // The server delimits matched text. Never interpret excerpts as HTML.
                      // eslint-disable-next-line no-control-regex
                      .split(/(\u0001[^\u0002]*\u0002)/g)
                      .map((part, i) =>
                        part.startsWith('\u0001') ? <mark key={i}>{part.slice(1, -1)}</mark> : part,
                      )}
                  </span>
                </button>
              </li>
            )
          })}
        </ol>
      )}
    </div>
  )
}
