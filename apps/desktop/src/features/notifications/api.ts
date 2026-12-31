import { useEffect } from 'react'
import { create } from 'zustand'
import { invokeBridge } from '../../lib/tauri'
import type { Preferences, Sound, SoundPack } from './model'

/** What is saved on this device. Absent until something has read it. */
const useSaved = create<{ preferences?: Preferences }>(() => ({}))

export async function notificationPreferences() {
  const saved = await invokeBridge<{ preferences: Preferences; volumeOff: boolean }>(
    'notification_preferences',
  )
  useSaved.setState({ preferences: saved.preferences })
  return saved
}
export const previewSound = (cue: Sound, pack?: string) =>
  invokeBridge<void>('preview_notification_sound', { cue, pack: pack ?? null })
export const soundPacks = () => invokeBridge<SoundPack[]>('sound_packs')
/** Ask for a file and install it. Null when no file was chosen. */
export const installSoundPack = () => invokeBridge<SoundPack | null>('install_sound_pack')
export const removeSoundPack = (pack: string) => invokeBridge<void>('remove_sound_pack', { pack })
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
/** The preview then ends, without an error. */
export const stopPreview = () => invokeBridge<void>('stop_sound_preview')
