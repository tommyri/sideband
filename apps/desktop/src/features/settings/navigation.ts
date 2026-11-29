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
  profileSection?: 'join' | 'backup' | 'device'
}

export const useSettings = create<{ route: Route | null; visit: number }>(() => ({
  route: null,
  visit: 0,
}))

type LeaveHandler = (destination: () => void) => void
let leaveHandler: LeaveHandler | undefined

export function registerSettingsLeaveHandler(handler: LeaveHandler) {
  leaveHandler = handler
  return () => {
    if (leaveHandler === handler) leaveHandler = undefined
  }
}

export function requestSettingsLeave(destination: () => void) {
  if (leaveHandler) leaveHandler(destination)
  else destination()
}

export function openSettings(section: SettingsSection, options?: Omit<Route, 'section'>) {
  const navigate = () =>
    useSettings.setState((state) => ({
      route: { section, ...options },
      visit: state.visit + 1,
    }))
  if (section === 'audio' && useSettings.getState().route?.section === 'audio') navigate()
  else requestSettingsLeave(navigate)
}
export function closeSettings() {
  requestSettingsLeave(() => useSettings.setState({ route: null }))
}
