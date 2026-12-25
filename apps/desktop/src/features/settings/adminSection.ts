import { createContext, useContext, useLayoutEffect, useRef, useState } from 'react'

export type Status = {
  dirty: boolean
  busy: boolean
  secret?: boolean
  /** Not read again since the connection dropped, so nothing can be saved. */
  waiting?: boolean
  /** The section shows its own message about its edits. */
  told?: boolean
}
export const AdminSection = createContext<((status: Status) => void) | null>(null)

// The host retains each section's last report while React suspends its effects.
// Draft values (including any secrets) stay local to the editor.
export function useAdminEdits(
  { dirty, busy, secret = false, waiting = false, told = false }: Status,
  enabled = true,
) {
  const report = useContext(AdminSection)
  useLayoutEffect(() => {
    if (enabled) report?.({ dirty, busy, secret, waiting, told })
  }, [report, dirty, busy, secret, waiting, told, enabled])
  return !!report
}

// Leaving a section that shows a secret unmounts it. What is kept here lasts until
// the window closes or a permission is lost, so it must never hold a secret.
export const AdminMemory = createContext<Map<string, unknown> | null>(null)
export function useAdminMemory<T>(key: string, make: () => T): T {
  const shared = useContext(AdminMemory)
  return useState(() => {
    const kept = (shared?.get(key) as T | undefined) ?? make()
    shared?.set(key, kept)
    return kept
  })[0]
}

// Restore focus for all entry points, including the Settings section picker.
// Closing an inner dialog before unmounting its parent lets the outer dialog
// restore its own opener instead.
export function useAdminDialog() {
  const dialog = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => {
    const element = dialog.current
    if (!element) return
    const opener = document.activeElement
    element.showModal()
    return () => {
      if (!element.open) return
      element.close()
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus({ preventScroll: true })
    }
  }, [])
  return dialog
}
