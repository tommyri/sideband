import { create } from 'zustand'
import type { AudioPreferences } from './audio/store'
import type { AudioSettingsFocus } from './audio/AudioSettings'

export const sections = {
  profile: 'Profile and devices',
  sync: 'Profile sync',
  audio: 'Audio',
  shortcuts: 'Global shortcuts',
  notifications: 'Notifications',
  display: 'Display',
  activity: 'Activity',
  privacy: 'Privacy',
  startup: 'Startup and closing',
  updates: 'Updates and build',
  help: 'Help',
} as const

export type SettingsSection = keyof typeof sections
type Route = {
  section: SettingsSection
  profileId?: string
  focusProfileName?: boolean
  backupFromChat?: boolean
  /** Privacy opens at Your stats. */
  focusStats?: boolean
  audioFocus?: AudioSettingsFocus
  /** Opens notifications at the settings for the current server. */
  atServer?: boolean
  audioDevices?: Pick<AudioPreferences, 'input' | 'output'>
  profileSection?: 'restore' | 'join' | 'pair' | 'backup' | 'device' | 'devices'
}

export const useSettings = create<{ route: Route | null; visit: number }>(() => ({
  route: null,
  visit: 0,
}))

type LeaveHandler = (destination: () => void) => void
type LeaveScope = 'page' | 'window'
const handlers: Partial<Record<LeaveScope, LeaveHandler>> = {}

export function registerSettingsLeaveHandler(handler: LeaveHandler, scope: LeaveScope = 'page') {
  handlers[scope] = handler
  return () => {
    if (handlers[scope] === handler) delete handlers[scope]
  }
}

export function requestSettingsLeave(destination: () => void, scope: LeaveScope = 'page') {
  const leaveHandler = handlers[scope]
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
  requestSettingsLeave(() =>
    requestSettingsLeave(() => useSettings.setState({ route: null }), 'window'),
  )
}
