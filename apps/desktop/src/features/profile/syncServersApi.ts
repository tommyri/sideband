import { listen } from '@tauri-apps/api/event'
import { invokeBridge, isTauri } from '../../lib/tauri'
import type { SyncOptions } from '../../lib/generated/SyncOptions'
import type { ProfileSyncStatus } from '../../lib/generated/ProfileSyncStatus'

export const listSyncServers = (profileId?: string) =>
  invokeBridge<SyncOptions>('sync_server_list', { profileId })
export const chooseSyncServer = (serverId: string, profileId?: string, refreshOnly = false) =>
  invokeBridge<void>('choose_sync_server', { serverId, profileId, refreshOnly })
export const verifySyncCopy = (profileId?: string) =>
  invokeBridge<void>('check_sync_copy', { profileId })
export const profileSyncStatus = (profileId?: string) =>
  invokeBridge<ProfileSyncStatus>('profile_sync_status', { profileId })
export const replaceSyncServer = (replaced: string, serverId: string, profileId?: string) =>
  invokeBridge<void>('replace_sync_server', { replaced, serverId, profileId })
export const removeSyncServer = (profileId: string, serverId: string, retained: string | null) =>
  invokeBridge<void>('remove_sync_server', { profileId, serverId, retained })
export const reviewSyncCopy = (profileId: string, serverId: string) =>
  invokeBridge<string | null>('review_sync_copy', { profileId, serverId })
export const deleteSyncCopy = (profileId: string, serverId: string, revision: string) =>
  invokeBridge<void>('delete_sync_copy', { profileId, serverId, revision })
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
