import { useEffect } from 'react'
import { create } from 'zustand'
import { invokeBridge } from '../../lib/tauri'
import type { Preferences, Sound } from './model'

/** What is saved on this device. Absent until something has read it. */
const useSaved = create<{ preferences?: Preferences }>(() => ({}))

export async function notificationPreferences() {
  const saved = await invokeBridge<{ preferences: Preferences; volumeOff: boolean }>(
    'notification_preferences',
  )
  useSaved.setState({ preferences: saved.preferences })
  return saved
}
export const previewSound = (cue: Sound) =>
  invokeBridge<void>('preview_notification_sound', { cue })
export async function saveNotificationPreferences(preferences: Preferences) {
  await invokeBridge<void>('save_notification_preferences', { preferences })
  useSaved.setState({ preferences })
}
export const testNotification = () => invokeBridge<void>('test_notification')

let reading: Promise<unknown> | undefined
/** The saved preferences, read once and current from then on. */
export function usePreferences() {
  const preferences = useSaved((s) => s.preferences)
  useEffect(() => {
    if (preferences) return
    reading ??= notificationPreferences()
      .catch(() => {})
      .finally(() => (reading = undefined))
  }, [preferences])
  return preferences
}
