import { useEffect } from 'react'
import { refreshShortcuts, suspendShortcuts, useShortcuts } from './store'
let revision = 0
export function ShortcutGuard() {
  useEffect(() => {
    let last: boolean | undefined
    const update = () => {
      const privateInput =
        document.activeElement instanceof HTMLInputElement &&
        document.activeElement.type === 'password'
      const suspended = privateInput || !!document.querySelector('[data-binding-capture="true"]')
      if (last === suspended) return
      last = suspended
      void suspendShortcuts(
        suspended,
        (revision = Math.max(revision + 1, Date.now() * 1000)),
      ).catch(() => {})
    }
    const observer = new MutationObserver(update)
    observer.observe(document.body, {
      subtree: true,
      attributes: true,
      attributeFilter: ['data-binding-capture'],
      childList: true,
    })
    // Use the local binding only when a native listener cannot deliver it.
    function local(e: KeyboardEvent) {
      const s = useShortcuts.getState().snapshot
      const binding = s?.preferences?.sharing
      if (
        !s ||
        !binding ||
        (!s.systemBinding && s.running) ||
        s.capturing ||
        s.suspended ||
        e.isComposing ||
        e.repeat ||
        e.code !== binding.trigger.key ||
        document.activeElement?.closest('input,textarea,select,[contenteditable=true]') ||
        document.querySelector('dialog[open],[data-binding-capture="true"]')
      )
        return
      const m = binding.modifiers
      if (
        !!m?.ctrl !== e.ctrlKey ||
        !!m?.shift !== e.shiftKey ||
        !!m?.meta !== e.metaKey ||
        !!m?.alt !== e.altKey
      )
        return
      e.preventDefault()
      window.dispatchEvent(new Event('sideband-toggle-sharing'))
    }
    window.addEventListener('keydown', local)
    document.addEventListener('focusin', update, true)
    const out = () => queueMicrotask(update)
    document.addEventListener('focusout', out, true)
    update()
    void refreshShortcuts().catch(() => {})
    const timer = setInterval(() => void refreshShortcuts().catch(() => {}), 2000)
    return () => {
      observer.disconnect()
      window.removeEventListener('keydown', local)
      document.removeEventListener('focusin', update, true)
      document.removeEventListener('focusout', out, true)
      clearInterval(timer)
    }
  }, [])
  return null
}
