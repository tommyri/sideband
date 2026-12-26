import type { StatsPage } from '../../lib/generated/StatsPage'
import type { StatsReview } from '../../lib/generated/StatsReview'
import type { StatsSettings } from '../../lib/generated/StatsSettings'
import { invokeBridge } from '../../lib/tauri'

export const statsSettings = (profileId: string) =>
  invokeBridge<StatsSettings>('stats_settings', { profileId })
/** One month such as `2027-10` or year such as `2027`. The latest month if it has nothing. */
export const statsPage = (profileId: string, period: string | null) =>
  invokeBridge<StatsPage>('stats_page', { profileId, period })
/** A year such as `2027` or `2027-H1` as a story. Without a period, the one
 * that Home shows now. */
export const statsReview = (profileId: string, period: string | null) =>
  invokeBridge<StatsReview | null>('stats_review', { profileId, period })
/** Home no longer shows this review. */
export const statsReviewSeen = (profileId: string, period: string) =>
  invokeBridge<void>('stats_review_seen', { profileId, period })
/** Asks where to save a PNG in base64. False if the member changed their mind. */
export const saveStatsPicture = (data: string) =>
  invokeBridge<boolean>('save_stats_picture', { data })
/** Recording starts once the notice is on screen. Answered, it never returns. */
export const statsNotice = (profileId: string, answered: boolean) =>
  invokeBridge<void>('stats_notice', { profileId, answered })
export const setStatsRecording = (profileId: string, recording: boolean) =>
  invokeBridge<void>('set_stats_recording', { profileId, recording })
export const deleteStats = (profileId: string) => invokeBridge<void>('delete_stats', { profileId })
