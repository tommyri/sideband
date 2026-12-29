import { useEffect, useState, type RefObject } from 'react'

/** Whether any of it is on the screen. */
export function useVisible(place: RefObject<HTMLElement | null>) {
  const [visible, setVisible] = useState(true)
  useEffect(() => {
    const observer = new IntersectionObserver(([entry]) => setVisible(entry!.isIntersecting))
    observer.observe(place.current!)
    return () => observer.disconnect()
  }, [place])
  return visible
}
