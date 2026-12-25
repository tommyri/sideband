import type { StatsSettings } from '../../lib/generated/StatsSettings'
import { invokeBridge } from '../../lib/tauri'

export const statsSettings = (profileId: string) =>
  invokeBridge<StatsSettings>('stats_settings', { profileId })
/** Recording starts once the notice is on screen. Answered, it never returns. */
export const statsNotice = (profileId: string, answered: boolean) =>
  invokeBridge<void>('stats_notice', { profileId, answered })
export const setStatsRecording = (profileId: string, recording: boolean) =>
  invokeBridge<void>('set_stats_recording', { profileId, recording })
export const deleteStats = (profileId: string) => invokeBridge<void>('delete_stats', { profileId })
