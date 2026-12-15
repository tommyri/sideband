import { useEffect, useEffectEvent, useReducer, useRef, useState } from 'react'
import { onChatEvent } from '../chat/api'

type Updates<T> = {
  server: string
  kind: 'serverSettingsChanged' | 'reactionLimitsChanged' | 'welcomePageChanged'
  read: (server: string) => Promise<T>
  enabled?: boolean
  busy: boolean
  dirty: boolean
  revision: string | undefined
  revisionOf: (snapshot: T) => string
  loaded: (snapshot: T) => void
  failed: (error: unknown) => void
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
  dirty,
  revision,
  revisionOf,
  loaded,
  failed,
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
  const accept = useEffectEvent((next: T) => {
    if (revision === revisionOf(next)) return
    if (dirty) setNewer(next)
    else apply(next)
  })
  const reject = useEffectEvent(failed)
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
    if (!enabled || busy || completed.current === request) return
    let active = true
    void read(server).then(
      (snapshot) => {
        if (!active) return
        completed.current = request
        accept(snapshot)
      },
      (error) => {
        if (!active) return
        completed.current = request
        reject(error)
      },
    )
    return () => {
      active = false
    }
  }, [busy, enabled, read, request, server])
  return { newer, apply, refresh }
}

export const settingsConflict = (error: unknown) =>
  !!error && typeof error === 'object' && 'code' in error && error.code === 'conflict'
