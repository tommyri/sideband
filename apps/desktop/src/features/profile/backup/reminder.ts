import { create } from 'zustand'

// This device creates and backs up only its primary profile. Keep one local
// bit until the reminder is shown. No server, message or profile data on disk.
const key = 'sideband.firstBackup'

function pending() {
  try {
    return localStorage.getItem(key) === 'pending'
  } catch {
    return false
  }
}

function persist(active: boolean) {
  try {
    if (active) localStorage.setItem(key, 'pending')
    else localStorage.removeItem(key)
  } catch {
    // A disabled or full store must never turn a successful send into a retry.
  }
}

export const useBackupReminder = create<{ waiting: boolean; conversation: string | null }>(() => ({
  waiting: pending(),
  conversation: null,
}))

export function queueBackupReminder() {
  persist(true)
  useBackupReminder.setState({ waiting: true, conversation: null })
}

export function clearBackupReminder() {
  persist(false)
  useBackupReminder.setState({ waiting: false, conversation: null })
}

export function messageDelivered(profileId: string | null | undefined, conversation: string) {
  if (profileId === 'primary' && useBackupReminder.getState().waiting)
    useBackupReminder.setState({ conversation })
}

// If the sender left before the acknowledgement, keep waiting for an
// opportunity to show the reminder instead of consuming it off screen.
export function backupReminderShown(conversation: string) {
  const current = useBackupReminder.getState()
  if (!current.waiting || current.conversation !== conversation) return
  persist(false)
  useBackupReminder.setState({ waiting: false })
}
