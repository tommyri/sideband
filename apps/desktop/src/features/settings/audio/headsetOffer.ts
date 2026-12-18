import { create } from 'zustand'

// One offer per installation, shared by every server and profile.
const key = 'sideband.headsetCheckDismissed'

export const useHeadsetOffer = create<boolean>(() => {
  try {
    return localStorage.getItem(key) !== 'true'
  } catch {
    return true
  }
})

export function dismissHeadsetCheck() {
  if (!useHeadsetOffer.getState()) return
  useHeadsetOffer.setState(false)
  try {
    localStorage.setItem(key, 'true')
  } catch {
    // Storage may be unavailable. Keep the offer dismissed for this session.
  }
}
