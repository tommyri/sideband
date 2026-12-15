import type { ProfileSyncStatus } from '../../lib/generated/ProfileSyncStatus'
import type { RelayStatus } from '../../lib/generated/RelayStatus'
import type { SyncServer } from '../../lib/generated/SyncServer'

/** A sync server's row label: whether it could be reached, then whether it holds the latest change. */
export function relayLabel(status: RelayStatus | undefined): string {
  switch (status?.reach) {
    case 'offline':
      return 'Offline'
    case 'signIn':
      return 'Sign in to sync'
    case 'syncOff':
      return 'Sync turned off'
    default:
      return status?.current ? 'Up to date' : 'Waiting to sync'
  }
}

/** How far this computer's latest change has traveled. */
export function syncSummary(
  progress: ProfileSyncStatus,
  current: SyncServer[] = [],
): { heading: string; detail: string } {
  const names = (list: RelayStatus[]) =>
    list
      .map(({ server }) => current.find((s) => s.id === server.id)?.name ?? server.name)
      .join(' and ')
  const servers = progress.servers
  const holding = servers.filter((s) => s.current)
  if (progress.pending || !holding.length)
    return {
      heading: 'Saved on this device',
      detail: 'Waiting to sync. Keep this device available until a sync server reconnects.',
    }
  const heading = `Synced to ${holding.length} of ${servers.length} servers`
  if (holding.length === servers.length)
    return {
      heading,
      detail:
        servers.length === 2
          ? 'Both sync servers have the latest profile update.'
          : 'Your sync server has the latest profile update.',
    }
  const behind = servers.filter((s) => !s.current)
  return {
    heading,
    detail: `${names(holding)} ${holding.length === 1 ? 'has' : 'have'} your latest change. Sideband will retry ${names(behind)}.`,
  }
}
