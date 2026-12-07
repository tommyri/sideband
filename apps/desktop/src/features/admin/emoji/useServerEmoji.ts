import { useCallback, useEffect, useRef, useState } from 'react'
import { errorText } from '../../../lib/errors'
import { getEmoji, listenForEmoji, type EmojiSetView } from '../../emoji/api'

/** A set the page can show: fetched from the server at least once. */
export type LoadedSet = EmojiSetView & {
  limits: NonNullable<EmojiSetView['limits']>
  ceilings: NonNullable<EmojiSetView['ceilings']>
}

export type ServerEmoji =
  | { state: 'loading' }
  /** `error` is the shell's message, or null when no set arrived in time. */
  | { state: 'failed'; error: string | null }
  | { state: 'ready'; set: LoadedSet }

/** How long to wait for a set fetched from the server before offering Retry. */
export const LOAD_TIMEOUT_MS = 10_000

const loaded = (set: EmojiSetView): set is LoadedSet =>
  set.supported && set.limits !== null && set.ceilings !== null

/**
 * The server's emoji set for the management page, read again from the shell
 * whenever `ss://emoji` reports a change to it. The shell applies each change
 * before it sends the event, and command replies never change the set.
 *
 * The shell fetches the set from the server on its own and keeps retrying;
 * until a fetched set arrives there are no limits to show. After a failed read,
 * or no fetched set within `LOAD_TIMEOUT_MS`, the result is `failed` and
 * `retry` reads it again.
 */
export function useServerEmoji(serverId: string): { emoji: ServerEmoji; retry: () => void } {
  const [emoji, setEmoji] = useState<ServerEmoji>({ state: 'loading' })
  const load = useRef<() => void>(() => {})
  useEffect(() => {
    let live = true
    let generation = 0
    let unlisten: (() => void) | undefined
    let timer: ReturnType<typeof setTimeout> | undefined
    let shown = false
    const read = () => {
      const request = ++generation
      getEmoji(serverId).then(
        (set) => {
          if (!live || request !== generation) return
          if (loaded(set)) {
            clearTimeout(timer)
            timer = undefined
            shown = true
            setEmoji({ state: 'ready', set })
          }
        },
        (error) => {
          if (!live || request !== generation) return
          clearTimeout(timer)
          timer = undefined
          setEmoji({ state: 'failed', error: errorText(error) })
        },
      )
    }
    const start = () => {
      clearTimeout(timer)
      timer = setTimeout(() => {
        timer = undefined
        if (live && !shown) setEmoji({ state: 'failed', error: null })
      }, LOAD_TIMEOUT_MS)
      read()
    }
    load.current = () => {
      if (!live) return
      setEmoji((old) => (old.state === 'ready' ? old : { state: 'loading' }))
      start()
    }
    // Listen first, so a change made while the first read runs is not missed.
    void listenForEmoji((event) => {
      if (event.serverId === serverId) read()
    }).then(
      (stop) => {
        if (live) unlisten = stop
        else stop()
        if (live) start()
      },
      () => {
        if (live) start()
      },
    )
    return () => {
      live = false
      clearTimeout(timer)
      unlisten?.()
    }
  }, [serverId])
  const retry = useCallback(() => load.current(), [])
  return { emoji, retry }
}
