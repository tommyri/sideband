import { useEffect, useRef, type RefObject } from 'react'

/** Calls `onDismiss` for a pointer press outside `inside` (and `also`). */
export function useDismiss(
  inside: RefObject<HTMLElement | null>,
  onDismiss: () => void,
  also?: HTMLElement | null,
) {
  const latest = useRef(onDismiss)
  useEffect(() => {
    latest.current = onDismiss
  })
  useEffect(() => {
    const outside = (event: Event) => {
      if (
        event.target instanceof Node &&
        !inside.current?.contains(event.target) &&
        !also?.contains(event.target)
      )
        latest.current()
    }
    document.addEventListener('pointerdown', outside, true)
    return () => document.removeEventListener('pointerdown', outside, true)
  }, [inside, also])
}
