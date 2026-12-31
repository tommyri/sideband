import type { ModerationAction } from '../../lib/generated/ModerationAction'
import type { ModerationDevice } from '../../lib/generated/ModerationDevice'
import type { ModerationPage } from '../../lib/generated/ModerationPage'
import { invokeBridge } from '../../lib/tauri'

export interface ModerationPageRequest {
  serverId: string
  bans: boolean
  before: string | null | undefined
  query: string
}
export const moderationPage = (request: ModerationPageRequest) =>
  invokeBridge<ModerationPage>('get_moderation_page', { ...request })
export const moderateMember = (serverId: string, action: ModerationAction) =>
  invokeBridge<void>('moderate_member', { serverId, action })
export const memberDevices = (serverId: string, userId: string) =>
  invokeBridge<ModerationDevice[]>('get_member_devices', { serverId, userId })
export const removeMemberDevice = (serverId: string, userId: string, deviceId: string) =>
  invokeBridge<void>('remove_member_device', { serverId, userId, deviceId })
export const deleteMember = (serverId: string, userId: string) =>
  invokeBridge<void>('delete_member', { serverId, userId })
