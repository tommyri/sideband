import { listen } from '@tauri-apps/api/event'
import { invokeBridge, isTauri } from '../../lib/tauri'
import type { SyncOptions } from '../../lib/generated/SyncOptions'
import type { ProfileSyncStatus } from '../../lib/generated/ProfileSyncStatus'

export const listSyncServers = () => invokeBridge<SyncOptions>('sync_server_list')
export const chooseSyncServer = (serverId: string) =>
  invokeBridge<void>('choose_sync_server', { serverId })
export const verifySyncCopy = () => invokeBridge<void>('check_sync_copy')
export const profileSyncStatus = () => invokeBridge<ProfileSyncStatus>('profile_sync_status')
export const replaceSyncServer = (replaced: string, serverId: string) =>
  invokeBridge<void>('replace_sync_server', { replaced, serverId })
/** Sync now instead of at the next poll. Progress arrives through `onProfileSync`. */
export const syncProfileNow = () => invokeBridge<void>('sync_profile_now')

/** Calls `changed` after background sync progress or synced memberships change. */
export async function onProfileSync(changed: () => void): Promise<() => void> {
  if (!isTauri()) return () => {}
  const stops = await Promise.all([
    listen('ss://profile-sync', changed),
    listen('ss://profile-defaults', changed),
  ])
  return () => stops.forEach((stop) => stop())
}
