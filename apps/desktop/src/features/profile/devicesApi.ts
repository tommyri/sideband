import { listen } from '@tauri-apps/api/event'
import { invokeBridge, isTauri } from '../../lib/tauri'
import type { DevicesView } from '../../lib/generated/DevicesView'

export const listDevices = (profileId?: string) =>
  invokeBridge<DevicesView>('profile_devices', { profileId })
export const removeDevice = (id: string, profileId?: string) =>
  invokeBridge<DevicesView>('remove_profile_device', { id, profileId })
export const retryDeviceRemovals = (profileId?: string) =>
  invokeBridge<DevicesView>('retry_device_removals', { profileId })
export const removeUnrecognizedDevice = (serverId: string, key: string, profileId?: string) =>
  invokeBridge<DevicesView>('remove_unrecognized_device', { serverId, key, profileId })

/** Calls `changed` when a background retry applies a removal or the copy changes. */
export async function onDevicesChanged(changed: () => void): Promise<() => void> {
  if (!isTauri()) return () => {}
  const stops = await Promise.all([
    listen('ss://profile-devices', changed),
    listen('ss://profile-sync', changed),
  ])
  return () => stops.forEach((stop) => stop())
}
