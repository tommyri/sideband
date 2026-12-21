import type { SearchResult } from '../../lib/generated/SearchResult'
import { invokeBridge } from '../../lib/tauri'

export function recentChannels(serverId: string) {
  return invokeBridge<SearchResult[]>('recent_channels', { serverId })
}
