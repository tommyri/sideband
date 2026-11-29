import { listen } from '@tauri-apps/api/event'
import { invokeBridge, isTauri } from '../../lib/tauri'
import type { DevicesView } from '../../lib/generated/DevicesView'

export const listDevices = () => invokeBridge<DevicesView>('profile_devices')
export const removeDevice = (id: string) =>
  invokeBridge<DevicesView>('remove_profile_device', { id })
export const retryDeviceRemovals = () => invokeBridge<DevicesView>('retry_device_removals')
export const removeUnrecognizedDevice = (serverId: string, key: string) =>
  invokeBridge<DevicesView>('remove_unrecognized_device', { serverId, key })

/** Calls `changed` when a background retry applies a removal or the copy changes. */
export async function onDevicesChanged(changed: () => void): Promise<() => void> {
  if (!isTauri()) return () => {}
  const stops = await Promise.all([
    listen('ss://profile-devices', changed),
    listen('ss://profile-sync', changed),
  ])
  return () => stops.forEach((stop) => stop())
}
