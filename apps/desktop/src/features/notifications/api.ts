import { invokeBridge } from '../../lib/tauri'
import type { Preferences, Sound } from './model'

export const notificationPreferences = () =>
  invokeBridge<{ preferences: Preferences; volumeOff: boolean }>('notification_preferences')
export const previewSound = (cue: Sound) =>
  invokeBridge<void>('preview_notification_sound', { cue })
export const saveNotificationPreferences = (preferences: Preferences) =>
  invokeBridge<void>('save_notification_preferences', { preferences })
export const testNotification = () => invokeBridge<void>('test_notification')
