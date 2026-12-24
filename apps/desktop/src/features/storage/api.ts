import type { SettingsChangeView } from '../../lib/generated/SettingsChangeView'
import { invokeBridge } from '../../lib/tauri'
export { settingsConflict as isConflict } from '../admin/useSettingsUpdates'

export type Unit = 'days' | 'weeks' | 'months' | 'years'
export type Period = { value: number; unit: Unit }
export type Usage = {
  files: number
  bytes: number
  storedBytes: number
  reclaimableBytes: number
  privateFiles: number
  privateBytes: number
}
export type Overview = {
  policy: { period: Period | null; revision: string; needsChoice: boolean }
  usage: Usage
  change: SettingsChangeView | null
}
export type Sort = 'largest' | 'oldest'
export type Group = 'channel' | 'member'
export type Bucket = { id: string; name: string; files: number; bytes: number }
export type UploadFile = {
  id: string
  filename: string
  size: number
  createdAtMs: number
  channelId: string
  channelName: string
  memberId: string
  memberName: string
}
export type Rule =
  | { kind: 'selection'; ids: string[] }
  | { kind: 'channel'; channelId: string }
  | { kind: 'member'; memberId: string }
  | { kind: 'olderThan'; beforeMs: number; serverWide: boolean }
  | { kind: 'largerThan'; bytes: number; serverWide: boolean }
export type Change =
  { kind: 'cleanup'; rule: Rule } | { kind: 'retention'; period: Period | null; revision: string }
export type Review = { token: string; usage: Usage }

export const getUploadStorage = (serverId: string) =>
  invokeBridge<Overview>('get_upload_storage', { serverId })
export async function uploadPeriod(serverId: string) {
  const { period } = await invokeBridge<{ period: Period | null }>('upload_period', { serverId })
  return period
}
export const uploadFiles = (serverId: string, sort: Sort, offset: number, limit: number) =>
  invokeBridge<UploadFile[]>('upload_files', { serverId, sort, offset, limit })
export const uploadBreakdown = (serverId: string, group: Group, offset: number, limit: number) =>
  invokeBridge<Bucket[]>('upload_breakdown', { serverId, group, offset, limit })
export const reviewUploads = (serverId: string, change: Change) =>
  invokeBridge<Review>('review_uploads', { serverId, change })
export const applyUploads = (serverId: string, change: Change, token: string) =>
  invokeBridge<Review>('apply_uploads', { serverId, change, token })

export type StorageTab = 'overview' | 'files' | 'retention'
export type Confirmation = {
  title: string
  description: string
  usage: Usage
  retention?: boolean
}
export type StorageProps = {
  serverId: string
  channelKinds: ReadonlyMap<string, number>
  overview: Overview
  connected: boolean
  /** Not read again since the connection dropped, or since `recheck`. */
  waiting: boolean
  recheck: () => void
  refresh: () => Promise<Overview>
  setNotice: (message: string) => void
  selectTab: (tab: StorageTab) => void
  close: () => void
  confirmReview: (options: Confirmation) => Promise<boolean>
}

export function formatPeriod(period: Period | null) {
  if (!period) return 'Forever'
  return `${period.value} ${period.value === 1 ? period.unit.slice(0, -1) : period.unit}`
}

export function formatBytes(bytes: number) {
  if (!bytes) return '0 MiB'
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB']
  let index = 0
  while (bytes >= 1024 && index < units.length - 1) {
    bytes /= 1024
    index++
  }
  return `${Number(bytes.toFixed(1))} ${units[index]}`
}
