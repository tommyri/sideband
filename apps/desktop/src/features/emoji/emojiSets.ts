// The custom emoji set of each server (#78), one copy per server for every
// reader in the window: chat, the picker and the Manage emoji page read it
// through the hooks in `useEmojiSet.ts`. The set comes from `get_emoji` and
// is kept in step by the one `ss://emoji` listener; a server is read when its
// first reader arrives, so more readers cost no more reads.
import { getEmoji, listenForEmoji, type EmojiEvent, type EmojiLimitsView } from './api'
import type { EmojiSetView } from './api'

export type EmojiSetState = {
  /**
   * The set as last read or changed by an event; null until a read answers.
   * Parts that did not change keep their objects, and an unchanged set is
   * the same object.
   */
  set: EmojiSetView | null
  /** Reads answered so far, successful or not. */
  answers: number
  /** Counts every answered read and every event applied, changed or not. */
  revision: number
  /** The newest answered read failed; cleared by the next one that succeeds. */
  error: { reason: unknown } | null
}

const initial: EmojiSetState = { set: null, answers: 0, revision: 0, error: null }

/** What the shell answered, with nothing (outside the shell) as no set. */
const asSet = (view: Partial<EmojiSetView> | null | undefined): EmojiSetView => ({
  supported: !!view?.supported,
  current: !!view?.current,
  emoji: Array.isArray(view?.emoji) ? view.emoji : [],
  limits: view?.limits ?? null,
  ceilings: view?.ceilings ?? null,
})
const states = new Map<string, EmojiSetState>()
const watchers = new Map<string, number>()
// The newest request per server; an older reply is dropped.
const requests = new Map<string, number>()
let request = 0
const changed = new Set<() => void>()
// Set while the listener is being added or in place.
let listener: { stop?: () => void } | null = null
// A failed read is tried again after 1, 2, 4… seconds, at most a minute
// apart, while the set is still shown.
const retries = new Map<string, { attempt: number; timer?: ReturnType<typeof setTimeout> }>()
const RETRY_FIRST_MS = 1000
const RETRY_MAX_MS = 60_000

/** The state of `server`'s set now. */
export const emojiSetState = (server: string) => states.get(server) ?? initial

function update(server: string, next: Partial<EmojiSetState>) {
  states.set(server, { ...emojiSetState(server), ...next })
  for (const notify of changed) notify()
}

const sameLimits = (a: EmojiLimitsView | null, b: EmojiLimitsView | null) =>
  a === b ||
  (!!a &&
    !!b &&
    a.imageBytes === b.imageBytes &&
    a.frames === b.frames &&
    a.emoji === b.emoji &&
    a.addsPer10Minutes === b.addsPer10Minutes)

/** `next`, keeping each part of `old` that it does not change. */
function merge(old: EmojiSetView | null, next: EmojiSetView): EmojiSetView {
  if (!old) return next
  const emoji =
    old.emoji.length === next.emoji.length &&
    old.emoji.every((e, i) => JSON.stringify(e) === JSON.stringify(next.emoji[i]))
      ? old.emoji
      : next.emoji
  const limits = sameLimits(old.limits, next.limits) ? old.limits : next.limits
  const ceilings = sameLimits(old.ceilings, next.ceilings) ? old.ceilings : next.ceilings
  return old.supported === next.supported &&
    old.current === next.current &&
    emoji === old.emoji &&
    limits === old.limits &&
    ceilings === old.ceilings
    ? old
    : { ...next, emoji, limits, ceilings }
}

function stopRetry(server: string) {
  clearTimeout(retries.get(server)?.timer)
  retries.delete(server)
}

function retryLater(server: string) {
  if (!watchers.get(server)) return
  const retry = retries.get(server) ?? { attempt: 0 }
  clearTimeout(retry.timer)
  const delay = Math.min(RETRY_MAX_MS, RETRY_FIRST_MS * 2 ** retry.attempt)
  retry.attempt += 1
  retry.timer = setTimeout(() => {
    retry.timer = undefined
    if (watchers.get(server)) read(server)
  }, delay)
  retries.set(server, retry)
}

function read(server: string) {
  const id = ++request
  requests.set(server, id)
  let reply: Promise<EmojiSetView | undefined>
  try {
    reply = Promise.resolve(getEmoji(server))
  } catch (reason) {
    reply = Promise.reject(reason)
  }
  reply.then(
    (view) => {
      if (requests.get(server) !== id) return
      requests.delete(server)
      stopRetry(server)
      const state = emojiSetState(server)
      update(server, {
        set: merge(state.set, asSet(view)),
        answers: state.answers + 1,
        revision: state.revision + 1,
        error: null,
      })
    },
    (reason: unknown) => {
      if (requests.get(server) !== id) return
      requests.delete(server)
      update(server, { answers: emojiSetState(server).answers + 1, error: { reason } })
      retryLater(server)
    },
  )
}

function apply({ serverId, change }: EmojiEvent) {
  const { set, revision } = emojiSetState(serverId)
  // A set not read yet, or a read still on its way that may predate this
  // change, is read again instead of changed here.
  if (!set || requests.has(serverId)) {
    if (watchers.get(serverId)) read(serverId)
    return
  }
  let next: EmojiSetView
  if (change?.kind === 'created') {
    const name = change.emoji.name.toLowerCase()
    next = {
      ...set,
      supported: true,
      emoji: [...set.emoji.filter((e) => e.name.toLowerCase() !== name), change.emoji],
    }
  } else if (change?.kind === 'deleted')
    next = { ...set, emoji: set.emoji.filter((e) => e.id !== change.emoji.id) }
  else if (change?.kind === 'limits')
    next = { ...set, limits: change.limits, ceilings: change.ceilings }
  else {
    // `replaced`, or a change this app does not know: read the whole set.
    read(serverId)
    return
  }
  update(serverId, { set: merge(set, next), revision: revision + 1 })
}

function listenOnce() {
  if (listener) return
  const current: { stop?: () => void } = {}
  listener = current
  let added: Promise<() => void>
  try {
    added = Promise.resolve(listenForEmoji(apply))
  } catch (reason) {
    added = Promise.reject(reason)
  }
  added.then(
    (stop) => {
      if (listener !== current) return stop()
      current.stop = stop
      // A change made before the listener was in place would be missed.
      for (const server of watchers.keys()) read(server)
    },
    () => {
      // Outside the shell (tests, a plain browser) there are no events.
      if (listener === current) listener = null
    },
  )
}

/**
 * Show `server`'s set until the returned function is called; `notify` runs
 * after every change to any set. The first reader of a server reads it
 * again (the copy held from before is shown meanwhile), and so does a reader
 * that arrives while its last read failed.
 */
export function watchEmojiSet(server: string, notify: () => void) {
  changed.add(notify)
  const count = watchers.get(server) ?? 0
  watchers.set(server, count + 1)
  if (count === 0) {
    listenOnce()
    read(server)
  } else if (emojiSetState(server).error && !requests.has(server)) read(server)
  return () => {
    changed.delete(notify)
    const left = (watchers.get(server) ?? 1) - 1
    if (left > 0) watchers.set(server, left)
    else {
      watchers.delete(server)
      stopRetry(server)
    }
  }
}

/** Read `server`'s set again now, as Retry asks; the retry delay starts over. */
export function refreshEmojiSet(server: string) {
  stopRetry(server)
  read(server)
}

/** Forget every set and stop listening. For tests. */
export function resetEmojiSets() {
  for (const server of [...retries.keys()]) stopRetry(server)
  listener?.stop?.()
  listener = null
  states.clear()
  requests.clear()
  watchers.clear()
  changed.clear()
}
