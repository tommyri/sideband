// The custom emoji of one server (#78), from the one copy per server that
// `emojiSets.ts` keeps in step with the shell through `get_emoji` and the
// `ss://emoji` event. Every reader shares that copy, so a conversation with
// many messages, the picker and the Manage emoji page together ask the shell
// once. Chat reads `useEmojiSet`, the picker `useEmojiSetView` and the
// Manage emoji page `useManagedEmojiSet`.
import { useCallback, useEffect, useMemo, useState, useSyncExternalStore } from 'react'
import { errorText } from '../../lib/errors'
import { useWaiting } from '../admin/useWrite'
import type { EmojiSetView, EmojiView } from './api'
import { emojiSetState, refreshEmojiSet, watchEmojiSet } from './emojiSets'

export { resetEmojiSets } from './emojiSets'

export type CustomEmoji = EmojiView & { image: string }
export type EmojiSet = {
  /** Whether the server has custom emoji, or (offline) a saved set exists. */
  supported: boolean
  /** Oldest first, as the shell gives them. */
  list: readonly CustomEmoji[]
  /** By lowercase name. A Map, so names such as `constructor` stay names. */
  byName: ReadonlyMap<string, CustomEmoji>
  byId: ReadonlyMap<string, CustomEmoji>
  current: boolean
}

const noEmoji: readonly EmojiView[] = []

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

const useWatch = (server: string) =>
  useCallback((notify: () => void) => watchEmojiSet(server, notify), [server])

/**
 * The custom emoji of `server`; empty until the shell answers. Each emoji's
 * `image` is `stillSrc` while the operating system asks for reduced motion,
 * otherwise `src`. A change to the limits alone, or a read that gives back
 * the set held, keeps the same object.
 */
export function useEmojiSet(server: string): EmojiSet {
  const set = useSyncExternalStore(useWatch(server), () => emojiSetState(server).set)
  const still = useReducedMotion()
  const supported = !!set?.supported
  const current = !!set?.current
  const emoji = set?.emoji ?? noEmoji
  return useMemo(() => {
    const list = emoji.map((e) => ({ ...e, image: still ? e.stillSrc : e.src }))
    return {
      supported,
      current,
      list,
      byId: new Map(list.map((e) => [e.id, e])),
      byName: new Map(list.map((e) => [e.name.toLowerCase(), e])),
    }
  }, [supported, current, emoji, still])
}

export type EmojiSetViewState = {
  /** The whole set, limits included; null until the shell answers. */
  set: EmojiSetView | null
  /** No read of this server's set has answered yet. */
  loading: boolean
}

/**
 * `server`'s whole set as the shell gives it, for the picker. A failed read
 * keeps the set held; with none, `set` stays null.
 */
export function useEmojiSetView(server: string): EmojiSetViewState {
  const state = useSyncExternalStore(useWatch(server), () => emojiSetState(server))
  return { set: state.set, loading: state.answers === 0 }
}

/** A set the Manage emoji page can show: fetched from the server at least once. */
export type LoadedSet = EmojiSetView & {
  limits: NonNullable<EmojiSetView['limits']>
  ceilings: NonNullable<EmojiSetView['ceilings']>
}

export type ManagedEmoji =
  | { state: 'loading' }
  /** `error` is the shell's message, or null when no set arrived in time. */
  | { state: 'failed'; error: string | null }
  /** `revision` changes with every read answered and every event applied. */
  | { state: 'ready'; set: LoadedSet; revision: number }

/** How long to wait for a set fetched from the server before offering Retry. */
export const LOAD_TIMEOUT_MS = 10_000
const RECHECK_MS = 1000

const loaded = (set: EmojiSetView | null): set is LoadedSet =>
  !!set?.supported && set.limits !== null && set.ceilings !== null

type Shown = { set: LoadedSet; revision: number }
// `since`: the answers counted when the page arrived at a failed set or Retry
// was chosen; until the next answer the page shows Loading. `shown`: the
// last fetched set the page showed, kept when a later answer has no limits.
type Wait = {
  server: string
  attempt: number
  since: number | null
  timedOut: boolean
  shown: Shown | null
}

const arrive = (server: string): Wait => {
  const { error, answers } = emojiSetState(server)
  return { server, attempt: 0, since: error ? answers : null, timedOut: false, shown: null }
}

/**
 * `server`'s set for the Manage emoji page. The shell fetches the set from
 * the server on its own and keeps retrying; until a fetched set arrives
 * there are no limits to show, and an answer without them later leaves the
 * set shown as it was. A failed read, or no fetched set within
 * `LOAD_TIMEOUT_MS` of arriving or of `retry`, gives `failed`; `retry` reads
 * the set again at once. `waiting` starts when no longer `connected` and lasts
 * until the shell has the server's own set again. Until then the last set
 * stays as it was, also when a read fails.
 */
export function useManagedEmojiSet(
  server: string,
  connected = true,
): { emoji: ManagedEmoji; retry: () => void; waiting: boolean; recheck: () => void } {
  const state = useSyncExternalStore(useWatch(server), () => emojiSetState(server))
  const [stored, setWait] = useState(() => arrive(server))
  let wait = stored
  if (wait.server !== server) {
    wait = arrive(server)
    setWait(wait)
  }
  if (
    loaded(state.set) &&
    (wait.shown?.set !== state.set || wait.shown.revision !== state.revision)
  ) {
    wait = { ...wait, shown: { set: state.set, revision: state.revision } }
    setWait(wait)
  }
  const { attempt } = wait
  useEffect(() => {
    const timer = setTimeout(() => {
      if (loaded(emojiSetState(server).set)) return
      setWait((old) =>
        old.server === server && old.attempt === attempt ? { ...old, timedOut: true } : old,
      )
    }, LOAD_TIMEOUT_MS)
    return () => clearTimeout(timer)
  }, [server, attempt])
  const retry = useCallback(() => {
    const since = emojiSetState(server).answers
    setWait((old) => ({ ...old, attempt: old.attempt + 1, since, timedOut: false }))
    refreshEmojiSet(server)
  }, [server])
  const { waiting, checked, recheck } = useWaiting(connected)
  const [asked, setAsked] = useState(0)
  useEffect(() => {
    if (!waiting || !connected) return
    const { answers } = emojiSetState(server)
    // An unchanged set sends no event, so ask until the shell has it.
    const check = () => {
      const now = emojiSetState(server)
      if (now.answers === answers) return
      if (!now.error && loaded(now.set) && now.set.current) checked()
      else timer ??= setTimeout(() => setAsked((n) => n + 1), RECHECK_MS)
    }
    let timer: ReturnType<typeof setTimeout> | undefined
    const stop = watchEmojiSet(server, check)
    refreshEmojiSet(server)
    return () => {
      clearTimeout(timer)
      stop()
    }
  }, [waiting, connected, server, checked, asked])
  const timedOut: ManagedEmoji = { state: 'failed', error: null }
  const emoji: ManagedEmoji =
    (!connected || waiting) && wait.shown
      ? { state: 'ready', ...wait.shown }
      : wait.since !== null && state.answers === wait.since
        ? wait.timedOut
          ? timedOut
          : { state: 'loading' }
        : state.error
          ? { state: 'failed', error: errorText(state.error.reason) }
          : wait.shown
            ? { state: 'ready', ...wait.shown }
            : wait.timedOut
              ? timedOut
              : { state: 'loading' }
  return {
    emoji,
    retry,
    waiting,
    // Ask again even when it was still waiting.
    recheck: () => {
      recheck()
      setAsked((n) => n + 1)
    },
  }
}
