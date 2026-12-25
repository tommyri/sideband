import { create } from 'zustand'
import type { SettingsReset } from '../../lib/generated/SettingsReset'
import { invokeBridge } from '../../lib/tauri'

/** Settings that started from the defaults because their file was damaged. */
export const useSettingsReset = create<SettingsReset & { bar: boolean }>(() => ({
  audio: false,
  shortcuts: false,
  bar: false,
}))

export async function loadSettingsReset() {
  const reset = await invokeBridge<SettingsReset>('settings_reset')
  useSettingsReset.setState({ ...reset, bar: reset.audio || reset.shortcuts })
}

export const dismissResetBar = () => useSettingsReset.setState({ bar: false })

/** The person has seen the defaults on this page, or replaced them. */
export const acceptReset = (page: keyof SettingsReset) =>
  useSettingsReset.setState({ [page]: false })
