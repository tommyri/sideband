import { useCallback, useSyncExternalStore } from 'react'

/** Whether the window matches a media query, updated as the window changes. */
export function useMediaQuery(query: string) {
  const subscribe = useCallback(
    (update: () => void) => {
      const list = window.matchMedia?.(query)
      list?.addEventListener?.('change', update)
      return () => list?.removeEventListener?.('change', update)
    },
    [query],
  )
  return useSyncExternalStore(subscribe, () => window.matchMedia?.(query).matches ?? false)
}
