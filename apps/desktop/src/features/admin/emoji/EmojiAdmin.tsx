import { useAdminEdits } from '../../settings/adminSection'
import { interrupted, interruption, useOutcome, useWrite } from '../useWrite'
import { useLayoutEffect, useRef, useState } from 'react'
import { ChevronLeft, ChevronRight } from 'lucide-react'
import { errorText } from '../../../lib/errors'
import { serverName } from '../../../lib/serverName'
import type { ServerSummary } from '../../../lib/generated/ServerSummary'
import type { ServerView } from '../../../lib/generated/ServerView'
import type { EmojiView } from '../../emoji/api'
import { removeCustomEmoji } from '../../emoji/remove'
import { useManagedEmojiSet } from '../../emoji/useEmojiSet'
import { useTime } from '../../display/time'
import { EmojiImage } from './EmojiImage'
import { EmojiLimits } from './EmojiLimits'
import { RemoveEmojiDialog } from './RemoveEmojiDialog'
import { count, limitsSummary } from './model'
import './emoji-admin.css'

type Focus = { kind: 'heading' } | { kind: 'limits' } | { kind: 'remove'; id: string }
type Pending = { emoji: EmojiView; error: string }

/**
 * Server administration → Emoji, for Manage emoji (#78): the whole set with
 * Remove on every emoji, the count and the limits. Members add emoji from the
 * picker, so there is no Add emoji here.
 */
export function EmojiAdmin({
  server,
  view,
  connected = true,
  back,
}: {
  server: ServerSummary
  view: ServerView
  connected?: boolean
  back?: () => void
}) {
  const { addedOn } = useTime()
  const { emoji, retry, waiting, recheck } = useManagedEmojiSet(server.id, connected)
  const { send, saving, lost, settle } = useWrite<EmojiView>(connected)
  const paused = !connected || waiting || !!lost
  const name = serverName(server)
  const [page, setPage] = useState<'emoji' | 'limits'>('emoji')
  const [pending, setPending] = useState<Pending | null>(null)
  useAdminEdits({ dirty: false, busy: saving, waiting: paused }, page === 'emoji')
  // Removed here and not yet gone from the set: the set changes only when
  // its `ss://emoji` event arrives.
  const [removed, setRemoved] = useState<ReadonlySet<string>>(new Set())
  const [announcement, setAnnouncement] = useState('')
  // Where focus goes after the next render: the heading on arrival, the
  // Limits row back from Emoji limits, a Remove button after the dialog.
  const focus = useRef<Focus | null>({ kind: 'heading' })
  const setFocus = (target: Focus) => (focus.current = target)
  const root = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const wanted = focus.current
    const element = root.current
    if (!wanted || !element || (wanted.kind !== 'heading' && emoji.state === 'loading')) return
    const heading = element.querySelector<HTMLElement>('h2')
    const target =
      wanted.kind === 'heading'
        ? heading
        : wanted.kind === 'limits'
          ? element.querySelector<HTMLElement>('.emoji-admin-limits')
          : [...element.querySelectorAll<HTMLElement>('[data-emoji]')].find(
              (button) => button.dataset.emoji === wanted.id,
            )
    ;(target ?? heading)?.focus()
    focus.current = null
  })

  const set = emoji.state === 'ready' ? emoji.set : null
  const limits = set?.limits ?? null
  const ceilings = set?.ceilings ?? null
  const list = set ? set.emoji.filter((e) => !removed.has(e.id)) : []
  const member = (id: string) => {
    if (id === view.ownUserId) return null
    const found = view.members.find((m) => m.id === id)
    return found?.displayName || found?.username || 'Unknown member'
  }

  function finishRemoval(target: EmojiView) {
    const index = list.findIndex((e) => e.id === target.id)
    const next = list[index + 1] ?? list[index - 1]
    setRemoved((old) => new Set(old).add(target.id))
    setPending(null)
    setAnnouncement(`:${target.name}: removed`)
    setFocus(next ? { kind: 'remove', id: next.id } : { kind: 'limits' })
  }
  useOutcome(lost, connected && !waiting, (target) => {
    settle()
    if (set?.emoji.some((e) => e.id === target.id))
      setPending({ emoji: target, error: interrupted.refused })
    else finishRemoval(target)
  })

  if (page === 'limits' && limits && ceilings)
    return (
      <EmojiLimits
        serverId={server.id}
        server={name}
        limits={limits}
        ceilings={ceilings}
        revision={emoji.state === 'ready' ? emoji.revision : 0}
        connected={connected}
        waiting={waiting}
        recheck={recheck}
        back={() => {
          setPage('emoji')
          setFocus({ kind: 'limits' })
        }}
      />
    )

  async function confirmRemove() {
    if (!pending || saving || paused) return
    const target = pending.emoji
    setPending({ ...pending, error: '' })
    try {
      const reply = await send(target, () => removeCustomEmoji(server.id, target.id))
      if (reply) finishRemoval(target)
      else recheck()
    } catch (error) {
      setPending({ emoji: target, error: errorText(error) })
    }
  }

  return (
    <div className="emoji-admin" ref={root}>
      {back && (
        <>
          <button
            type="button"
            className="emoji-admin-back"
            aria-label="Back to Server administration"
            onClick={back}
          >
            <ChevronLeft size={16} aria-hidden="true" />
            Server administration
          </button>
          <h2 className="settings-page-title" tabIndex={-1}>
            Emoji
          </h2>
        </>
      )}
      <p className="emoji-admin-description">
        All custom emoji on {name}. Members with Create emoji add them from the emoji picker; only
        members with Manage emoji see this page.
      </p>
      {emoji.state === 'failed' ? (
        <div className="emoji-admin-failed">
          <p role="alert">
            {emoji.error ??
              (server.status.kind === 'connected'
                ? `Couldn’t load emoji from ${name}.`
                : 'Reconnect to manage this server.')}
          </p>
          <button
            type="button"
            className="button secondary"
            disabled={!connected}
            onClick={() => {
              setFocus({ kind: 'heading' })
              retry()
            }}
          >
            Retry
          </button>
        </div>
      ) : !set || !limits || !ceilings ? (
        <p role="status">Loading emoji…</p>
      ) : (
        <>
          <p className="emoji-admin-count">
            {count(list.length)} of {count(limits.emoji)} emoji
          </p>
          {list.length >= limits.emoji && (
            <p className="emoji-admin-full">
              {list.length === limits.emoji
                ? `${name} has ${count(limits.emoji)} emoji, the most it allows.`
                : `${name} has ${count(list.length)} emoji, more than its limit of ${count(limits.emoji)}.`}{' '}
              Members can’t add more until you remove some or raise the limit.
            </p>
          )}
          <div className="admin-destinations">
            <button
              type="button"
              className="emoji-admin-limits"
              aria-labelledby="emoji-admin-limits-label"
              aria-describedby="emoji-admin-limits-description"
              onClick={() => setPage('limits')}
            >
              <span>
                <strong id="emoji-admin-limits-label">Limits</strong>
                <small id="emoji-admin-limits-description">{limitsSummary(limits)}</small>
              </span>
              <ChevronRight size={17} aria-hidden="true" />
            </button>
          </div>
          {list.length === 0 ? (
            <p className="emoji-admin-empty">{name} has no custom emoji yet.</p>
          ) : (
            <ul className="emoji-admin-list">
              {list.map((e) => {
                const who = member(e.createdBy)
                const shown = `Added by ${who ?? 'you'} · ${addedOn(e.createdAt)}${e.animated ? ' · Animated' : ''}`
                const spoken = `:${e.name}:, added by ${who ?? 'you'}, ${addedOn(e.createdAt, true)}${e.animated ? ', animated' : ''}`
                return (
                  <li key={e.id}>
                    <EmojiImage emoji={e} />
                    <span className="emoji-admin-text" aria-hidden="true">
                      <strong>:{e.name}:</strong>
                      <small>{shown}</small>
                    </span>
                    <span className="sr-only">{spoken}</span>
                    <button
                      type="button"
                      className="button secondary"
                      data-emoji={e.id}
                      disabled={paused}
                      aria-label={`Remove :${e.name}:`}
                      onClick={() => setPending({ emoji: e, error: '' })}
                    >
                      Remove
                    </button>
                  </li>
                )
              })}
            </ul>
          )}
        </>
      )}
      <p className="sr-only" role="status">
        {announcement}
      </p>
      {pending && (
        <RemoveEmojiDialog
          emoji={pending.emoji}
          addedBy={member(pending.emoji.createdBy) ?? 'You'}
          busy={saving}
          paused={paused}
          error={lost ? interruption(connected) : pending.error}
          keep={() => {
            setFocus({ kind: 'remove', id: pending.emoji.id })
            setPending(null)
          }}
          remove={() => void confirmRemove()}
        />
      )}
    </div>
  )
}
