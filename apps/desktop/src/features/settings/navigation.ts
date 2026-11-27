import { create } from 'zustand'
import type { AudioSettingsFocus } from './audio/AudioSettings'

export const sections = {
  profile: 'Profile and devices',
  sync: 'Sync servers',
  audio: 'Audio',
  shortcuts: 'Global shortcuts',
  notifications: 'Notifications',
  updates: 'Updates and build',
  admin: 'Server administration',
} as const

export type SettingsSection = keyof typeof sections
type Route = {
  section: SettingsSection
  audioFocus?: AudioSettingsFocus
  profileSection?: 'join' | 'backup'
}

export const useSettings = create<{ route: Route | null }>(() => ({ route: null }))

export function openSettings(section: SettingsSection, options?: Omit<Route, 'section'>) {
  useSettings.setState({ route: { section, ...options } })
}
export function closeSettings() {
  useSettings.setState({ route: null })
}
