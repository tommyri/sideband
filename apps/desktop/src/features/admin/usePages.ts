import { useEffect, useEffectEvent, useRef, useState } from 'react'
import { errorText } from '../../lib/errors'
import { accessDenied } from './useAdminChanges'
import { useWaiting } from './useWrite'

const pageSize = 50
/** Rows are ULID-keyed and arrive newest first, `pageSize` at a time. */
type Read<T> = (before: string | null) => Promise<T[]>
type Rows<T> = { rows: T[]; hasMore: boolean }
type Work = { refresh: boolean; older: boolean; stopped: boolean; running?: Promise<void> }

const without = <T extends { id: string }>(rows: T[], known: T[]) =>
  rows.filter((row) => !known.some(({ id }) => id === row.id))

// Rows that can change are read again as far back as they were loaded. Rows
// that never change only need the ones added since.
async function readNewest<T extends { id: string }>(
  read: Read<T>,
  held: Rows<T> | undefined,
  appendOnly: boolean,
  work: Work,
): Promise<Rows<T>> {
  const through = appendOnly ? held?.rows[0]?.id : held?.rows.at(-1)?.id
  const rows: T[] = []
  let hasMore: boolean
  let added: T[]
  do {
    const page = await read(rows.at(-1)?.id ?? null)
    added = without(page, rows)
    rows.push(...added)
    hasMore = page.length === pageSize
  } while (hasMore && added.length && through && added.at(-1)!.id > through && !work.stopped)
  const older = appendOnly && held ? without(held.rows, rows) : []
  return older.length ? { rows: [...rows, ...older], hasMore: held!.hasMore } : { rows, hasMore }
}

/** A paged administration list. `read` identifies the list: a new function
 * starts it over, and null removes its rows at once. Rows stay while it isn't
 * `enabled`, and `waiting` lasts until they have been read again. A refresh replaces the
 * loaded rows only when it succeeds, and `denied` runs if access was lost.
 * Requests run one at a time, so a refresh and an older page can't undo each
 * other, and a burst of changes needs one more read at most. */
export function usePages<T extends { id: string }>({
  read,
  enabled = true,
  appendOnly = false,
  denied,
}: {
  read: Read<T> | null
  enabled?: boolean
  appendOnly?: boolean
  denied?: () => void
}) {
  const [list, setList] = useState<Rows<T> & { read: Read<T> }>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const held = useRef(list)
  const active = useRef<Work>(undefined)
  const { waiting, checked, recheck } = useWaiting(enabled)

  const run = async (source: Read<T>, work: Work) => {
    const show = (rows: Rows<T>) => setList((held.current = { ...rows, read: source }))
    while (!work.stopped && (work.refresh || work.older)) {
      const kind = work.refresh ? 'refresh' : 'older'
      work[kind] = false
      const before = held.current?.read === source ? held.current : undefined
      try {
        let next: Rows<T>
        if (kind === 'refresh') next = await readNewest(source, before, appendOnly, work)
        else {
          const rows = before?.rows ?? []
          const page = await source(rows.at(-1)?.id ?? null)
          next = { rows: [...rows, ...without(page, rows)], hasMore: page.length === pageSize }
        }
        if (work.stopped) return
        show(next)
        setError('')
        // A refresh asked for meanwhile may be about a later change.
        if (kind === 'refresh' && !work.refresh) checked()
      } catch (e) {
        if (work.stopped) return
        setError(errorText(e))
        if (accessDenied(e)) {
          show({ rows: [], hasMore: false })
          denied?.()
        }
      }
    }
    work.running = undefined
    setBusy(false)
  }
  const request = async (kind: 'refresh' | 'older', background = false) => {
    const work = active.current
    if (!work || !read) return
    work[kind] = true
    if (!background) setBusy(true)
    await (work.running ??= run(read, work))
  }

  const begin = useEffectEvent(() => {
    setBusy(false)
    setError('')
    void request('refresh', true)
  })
  useEffect(() => {
    if (!read || !enabled) return
    const work: Work = { refresh: false, older: false, stopped: false }
    active.current = work
    // Start the first read, and mark the list as loading, with its new query.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    begin()
    return () => {
      work.stopped = true
      active.current = undefined
    }
  }, [read, enabled])

  const current = read && list?.read === read ? list : undefined
  return {
    rows: current?.rows ?? [],
    hasMore: !!current?.hasMore,
    /** The list was read at least once, however old it is. */
    known: !!current,
    loading: enabled && !!read && (busy || (!current && !error)),
    error: enabled ? error : '',
    waiting,
    /** Read again before relying on the rows, after a change without an answer. */
    recheck: () => {
      recheck()
      void request('refresh', true)
    },
    /** Keeps the page as it is while reading. */
    refreshInBackground: () => void request('refresh', true),
    refresh: () => request('refresh'),
    older: () => request('older'),
  }
}
