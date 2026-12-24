import { useEffect, useEffectEvent, useReducer, useRef, useState } from 'react'
import { onChatEvent } from '../chat/api'
import { useWaiting } from './useWrite'

const retryMs = 5000

type Updates<T> = {
  server: string
  kind: 'serverSettingsChanged' | 'reactionLimitsChanged' | 'welcomePageChanged'
  read: (server: string) => Promise<T>
  enabled?: boolean
  busy: boolean
  /** A form with its own unsaved values is open over the editor. Nothing is
   * read under it, except to find out what happened while offline. */
  covered?: boolean
  dirty: boolean
  revision: string | undefined
  revisionOf: (snapshot: T) => string
  loaded: (snapshot: T) => void
  failed: (error: unknown) => void
  /** The first version read after reconnecting or `recheck`. True when the
   * editor has taken it, and it needs no comparing. */
  returned?: (snapshot: T) => boolean
}

/** Invalidation carries no private fields. Read with the current permissions,
 * including after missed events. A write may publish before its reply arrives,
 * so queue that read until the editor has accepted or rejected the save. */
export function useSettingsUpdates<T>({
  server,
  kind,
  read,
  enabled = true,
  busy,
  covered = false,
  dirty,
  revision,
  revisionOf,
  loaded,
  failed,
  returned,
}: Updates<T>) {
  const [request, refresh] = useReducer((n: number) => n + 1, 0)
  const completed = useRef(-1)
  const [newer, setNewer] = useState<T | null>(null)
  const apply = (next: T) => {
    setNewer(null)
    loaded(next)
  }
  // Compare with the revision and edits at *completion*. An icon download
  // can take long enough to let an editor start typing during a clean read.
  const { waiting, checked, recheck } = useWaiting(enabled)
  const held = busy || (covered && !waiting)
  const accept = useEffectEvent((next: T) => {
    if (waiting) {
      checked()
      if (returned?.(next)) return
    }
    if (revision === revisionOf(next)) return
    if (dirty || covered) setNewer(next)
    else apply(next)
  })
  const reject = useEffectEvent((error: unknown) => {
    failed(error)
    return waiting
  })
  useEffect(() => {
    completed.current = -1
    if (!enabled) return
    return onChatEvent(({ serverId, event }) => {
      if (
        serverId === server &&
        (event.kind === kind ||
          event.kind === 'resynced' ||
          (kind === 'welcomePageChanged' && event.kind === 'channelsChanged'))
      )
        refresh()
    })
  }, [enabled, kind, server])
  useEffect(() => {
    if (!enabled || held || completed.current === request) return
    let active = true
    let retry: ReturnType<typeof setTimeout> | undefined
    void read(server).then(
      (snapshot) => {
        if (!active) return
        completed.current = request
        accept(snapshot)
      },
      (error) => {
        if (!active) return
        completed.current = request
        // Nothing can be saved before this has been read again.
        if (reject(error)) retry = setTimeout(refresh, retryMs)
      },
    )
    return () => {
      active = false
      clearTimeout(retry)
    }
  }, [held, enabled, read, request, server])
  const uncover = useEffectEvent(() => {
    if (newer && !dirty) apply(newer)
  })
  useEffect(() => {
    // Show what was held back while the form was open.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    if (!covered) uncover()
  }, [covered])
  return {
    newer,
    apply,
    refresh,
    waiting,
    /** Read again before saving, to find out about a change without an answer. */
    recheck: () => {
      recheck()
      refresh()
    },
  }
}

export const settingsConflict = (error: unknown) =>
  !!error && typeof error === 'object' && 'code' in error && error.code === 'conflict'
