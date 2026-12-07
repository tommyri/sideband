// The custom emoji of one server (#78), kept in step with the shell through
// `get_emoji` and the `ss://emoji` event. One copy per server is shared by
// every component that reads it, so a conversation with many messages asks
// the shell once. Each emoji carries `image`: `stillSrc` while the operating
// system asks for reduced motion, otherwise `src`.
import { useCallback, useMemo, useSyncExternalStore } from 'react'
import { getEmoji, listenForEmoji, type EmojiEvent, type EmojiSetView, type EmojiView } from './api'

export type CustomEmoji = EmojiView & { image: string }
export type EmojiSet = {
  /** Whether the server has custom emoji, or (offline) a saved set exists. */
  supported: boolean
  /** Oldest first, as the shell gives them. */
  list: readonly CustomEmoji[]
  /** By lowercase name. A Map, so names such as `constructor` stay names. */
  byName: ReadonlyMap<string, CustomEmoji>
}
type Held = { supported: boolean; emoji: readonly EmojiView[] }

const none: Held = { supported: false, emoji: [] }
const held = new Map<string, Held>()
const watchers = new Map<string, number>()
// The newest request per server; an older reply is dropped.
const requests = new Map<string, number>()
let request = 0
const changed = new Set<() => void>()
let listening = false
// A failed read is tried again after 1, 2, 4… seconds, at most a minute
// apart, while the set is still shown.
const retries = new Map<string, { attempt: number; timer?: ReturnType<typeof setTimeout> }>()
const RETRY_FIRST_MS = 1000
const RETRY_MAX_MS = 60_000

function same(a: Held, b: Held) {
  return (
    a.supported === b.supported &&
    a.emoji.length === b.emoji.length &&
    a.emoji.every((e, i) => JSON.stringify(e) === JSON.stringify(b.emoji[i]))
  )
}

function publish(server: string, next: Held) {
  // An unchanged set keeps its objects, so messages are not drawn again.
  if (same(held.get(server) ?? none, next)) return
  held.set(server, next)
  for (const notify of changed) notify()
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
    if (watchers.get(server)) fetchSet(server)
  }, delay)
  retries.set(server, retry)
}

function fetchSet(server: string) {
  const id = ++request
  requests.set(server, id)
  let reply: Promise<EmojiSetView | undefined>
  try {
    reply = Promise.resolve(getEmoji(server))
  } catch {
    // Outside the shell there is nothing to ask.
    requests.delete(server)
    return
  }
  reply.then(
    (view) => {
      if (requests.get(server) !== id) return
      requests.delete(server)
      stopRetry(server)
      publish(server, { supported: !!view?.supported, emoji: view?.emoji ?? [] })
    },
    () => {
      if (requests.get(server) !== id) return
      requests.delete(server)
      retryLater(server)
    },
  )
}

function apply({ serverId, change }: EmojiEvent) {
  // A set not read yet, or a read still on its way that may predate this
  // change, is read again instead of patched.
  if (!held.has(serverId) || requests.has(serverId)) {
    if (watchers.get(serverId)) fetchSet(serverId)
    return
  }
  const current = held.get(serverId)!
  if (change.kind === 'created') {
    const name = change.emoji.name.toLowerCase()
    publish(serverId, {
      supported: true,
      emoji: [...current.emoji.filter((e) => e.name.toLowerCase() !== name), change.emoji],
    })
  } else if (change.kind === 'deleted') {
    publish(serverId, {
      ...current,
      emoji: current.emoji.filter((e) => e.id !== change.emoji.id),
    })
  } else if (change.kind === 'replaced') fetchSet(serverId)
}

function listenOnce() {
  if (listening) return
  listening = true
  try {
    void Promise.resolve(listenForEmoji(apply)).then(
      // A change made before the listener was in place would be missed.
      () => {
        for (const server of watchers.keys()) fetchSet(server)
      },
      () => {
        listening = false
      },
    )
  } catch {
    // Outside the shell (tests, a plain browser) there are no events.
    listening = false
  }
}

function watch(server: string, notify: () => void) {
  changed.add(notify)
  const count = watchers.get(server) ?? 0
  watchers.set(server, count + 1)
  if (count === 0) {
    listenOnce()
    // Read again whenever the first reader arrives: the copy held from
    // before is shown meanwhile.
    fetchSet(server)
  }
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

const reducedMotionQuery = '(prefers-reduced-motion: reduce)'
function watchMotion(notify: () => void) {
  const query = globalThis.matchMedia?.(reducedMotionQuery)
  query?.addEventListener?.('change', notify)
  return () => query?.removeEventListener?.('change', notify)
}
const reducedMotion = () => !!globalThis.matchMedia?.(reducedMotionQuery)?.matches

/** Whether the operating system's reduced-motion setting is on. */
export function useReducedMotion(): boolean {
  return useSyncExternalStore(watchMotion, reducedMotion, () => false)
}

/** The custom emoji of `server`; empty until the shell answers. */
export function useEmojiSet(server: string): EmojiSet {
  const subscribe = useCallback((notify: () => void) => watch(server, notify), [server])
  const current = useSyncExternalStore(subscribe, () => held.get(server) ?? none)
  const still = useReducedMotion()
  return useMemo(() => {
    const list = current.emoji.map((e) => ({ ...e, image: still ? e.stillSrc : e.src }))
    return {
      supported: current.supported,
      list,
      byName: new Map(list.map((e) => [e.name.toLowerCase(), e])),
    }
  }, [current, still])
}

/** Forget every held set. For tests. */
export function resetEmojiSets() {
  for (const server of [...retries.keys()]) stopRetry(server)
  held.clear()
  requests.clear()
  watchers.clear()
  changed.clear()
  listening = false
}
