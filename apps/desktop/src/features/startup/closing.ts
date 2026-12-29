import { create } from 'zustand'
import { invokeBridge, isTauri } from '../../lib/tauri'

const key = 'sideband.closing'

function read() {
  try {
    return localStorage.getItem(key) === 'quit'
  } catch {
    // Without a saved choice, closing the window keeps Sideband running.
    return false
  }
}

interface Closing {
  quits: boolean
  error: string
  select: (quits: boolean) => void
}

export const useClosing = create<Closing>((set) => ({
  quits: read(),
  error: '',
  select(quits) {
    try {
      if (quits) localStorage.setItem(key, 'quit')
      else localStorage.removeItem(key)
    } catch {
      set({ error: 'Couldn’t save this choice on this device.' })
      return
    }
    set({ quits, error: '' })
    applyClosing()
  },
}))

/** Tells the native window, which decides what its close button does. */
export function applyClosing() {
  if (!isTauri()) return
  void invokeBridge('set_close_to_tray', { enabled: !useClosing.getState().quits }).catch((error) =>
    console.error('Could not apply the closing choice', error),
  )
}
