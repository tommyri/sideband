// The toast showing now (see Toast.tsx). One shows at a time; a new one
// replaces it.
import { create } from 'zustand'

/** How long a toast stays, unless it is hovered or focused. */
export const TOAST_MS = 8000

type Toast = { id: number; message: string }
export const useToasts = create<{ toast: Toast | null }>(() => ({ toast: null }))
let next = 0

/** Show `message` in place of any toast showing now. */
export function showToast(message: string) {
  useToasts.setState({ toast: { id: ++next, message } })
}

/** Dismiss the toast showing now. */
export function dismissToast() {
  useToasts.setState({ toast: null })
}
