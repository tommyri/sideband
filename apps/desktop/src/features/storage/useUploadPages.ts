import { useEffect, useState } from 'react'
import { errorText } from '../../lib/errors'

const pageSize = 100

// Key each list by its query. An old page must never append to the next sort,
// group or server. Native select menus need all of their options up front.
export function useUploadPages<K extends string, T extends { id: string }>(
  read: (serverId: string, key: K, offset: number, limit: number) => Promise<T[]>,
  serverId: string,
  key: K | null,
  all = false,
  enabled = true,
) {
  const [rows, setRows] = useState<T[]>([])
  const [offset, setOffset] = useState(0)
  const [more, setMore] = useState(false)
  const [error, setError] = useState('')
  useEffect(() => {
    if (!key || !enabled) return
    let active = true
    read(serverId, key, offset, pageSize)
      .then((page) => {
        if (!active) return
        setError('')
        setRows((current) => {
          // Simultaneous uploads can shift an item across a page boundary.
          const ids = new Set(current.map((row) => row.id))
          return [...current, ...page.filter((row) => !ids.has(row.id))]
        })
        if (page.length === pageSize) {
          if (all) setOffset(offset + pageSize)
          else setMore(true)
        }
      })
      .catch((e) => {
        if (active) setError(errorText(e))
      })
    return () => {
      active = false
    }
  }, [read, serverId, key, offset, all, enabled])
  function onScroll(list: HTMLElement) {
    if (more && list.scrollHeight - list.scrollTop - list.clientHeight < 240) {
      setMore(false)
      setOffset(offset + pageSize)
    }
  }
  return { rows, error: enabled ? error : '', onScroll }
}
