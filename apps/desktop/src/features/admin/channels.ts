import type { RoomAccess } from '../../lib/generated/RoomAccess'
import { invokeBridge } from '../../lib/tauri'
import type { AdminChannel } from '../../lib/generated/AdminChannel'
import type { ChannelAdminSnapshot } from '../../lib/generated/ChannelAdminSnapshot'
import type { ChannelAdminAction } from '../../lib/generated/ChannelAdminAction'
import type { ChannelFields } from '../../lib/generated/ChannelFields'
import type { ChannelProfile } from '../../lib/generated/ChannelProfile'
import type { RoomSettingsSnapshot } from '../../lib/generated/RoomSettingsSnapshot'
export const roomSettingsSnapshot = (serverId: string, channel: string) =>
  invokeBridge<RoomSettingsSnapshot>('room_settings_snapshot', { serverId, channel })
export const roomAccess = (serverId: string, channel: string) =>
  invokeBridge<RoomAccess>('room_access', { serverId, channel })
export const roomAdmins = (serverId: string, channel: string) =>
  invokeBridge<string[]>('room_admins', { serverId, channel })
export const channelSnapshot = (serverId: string) =>
  invokeBridge<ChannelAdminSnapshot>('channel_admin_snapshot', { serverId })
export const channelAction = (serverId: string, action: ChannelAdminAction) =>
  invokeBridge<void>('channel_admin_action', { serverId, action })
export const channelKind = (kind: number) =>
  kind === 1 ? 'Category' : kind === 3 ? 'Voice' : 'Text'
/** The channel no longer is as the editor opened it. */
export function channelChanged(original: AdminChannel, { channels }: ChannelAdminSnapshot) {
  const current = channels.find((channel) => channel.id === original.id)
  return (
    !current ||
    (['name', 'topic', 'kind', 'profile', 'bitrate', 'userLimit'] as const).some(
      (field) => current[field] !== original[field],
    )
  )
}
export const channelStale =
  'This channel changed or was removed on the server. Cancel and reopen the editor to load its latest settings.'
/** The channel is no longer where the Move form found it. */
export function channelMoved(original: AdminChannel, channels: AdminChannel[]) {
  const current = channels.find((channel) => channel.id === original.id)
  return (
    !!current && (current.parentId !== original.parentId || current.position !== original.position)
  )
}
/** The server puts a position past the end last. Channels hidden from this
 * account may follow the last one shown, so being last here proves nothing:
 * the channel must also have moved, past every channel it was shown with. */
function movedToEnd(channel: AdminChannel, before: AdminChannel[], after: AdminChannel[]) {
  const siblings = (channels: AdminChannel[]) =>
    channels
      .filter((c) => c.parentId === channel.parentId)
      .sort((a, b) => a.position - b.position)
      .map((c) => c.id)
  const was = before.find(({ id }) => id === channel.id)
  const order = siblings(before).filter((id) => id !== channel.id)
  return (
    !!was &&
    (was.parentId !== channel.parentId || channel.position > was.position) &&
    [...order, channel.id].join() === siblings(after).join()
  )
}
const hasFields = (channel: AdminChannel, fields: ChannelFields) =>
  channel.name === fields.name &&
  channel.topic === fields.topic &&
  (channel.kind !== 3 ||
    (channel.profile === fields.profile &&
      channel.bitrate === fields.bitrate &&
      (channel.userLimit || null) === (fields.userLimit || null)))
/** Whether the server's channels show that `action` was made. */
export function channelOutcome(
  action: ChannelAdminAction,
  before: ChannelAdminSnapshot,
  { channels }: ChannelAdminSnapshot,
) {
  if (action.kind === 'create')
    return channels.some(
      (channel) =>
        !before.channels.some(({ id }) => id === channel.id) &&
        channel.kind === action.channelKind &&
        channel.parentId === action.parentId &&
        hasFields(channel, action.fields),
    )
  const channel = channels.find(({ id }) => id === action.channel)
  if (action.kind === 'delete') return !channel
  if (!channel) return false
  if (action.kind === 'edit') return hasFields(channel, action.fields)
  if (action.kind !== 'move') return false
  if (channel.parentId !== action.parentId) return false
  return (
    channel.position === action.position ||
    (channel.position < action.position && movedToEnd(channel, before.channels, channels))
  )
}
export function validFields(
  fields: ChannelFields,
  kind: number,
  profiles: ChannelProfile[],
): ChannelFields {
  const name = fields.name.trim()
  if (!name || [...name].length > 64) throw new Error('Name must be 1 to 64 characters.')
  if ([...fields.topic].length > 1024) throw new Error('Topic must be at most 1024 characters.')
  if (kind === 3) {
    const profile = profiles.find((p) => p.id === fields.profile)
    if (!profile) throw new Error('Choose a voice profile.')
    if (
      fields.bitrate !== null &&
      (!Number.isInteger(fields.bitrate) ||
        fields.bitrate < profile.minBitrate ||
        fields.bitrate > profile.maxBitrate)
    )
      throw new Error('Bitrate is outside the profile range.')
    if (
      fields.userLimit !== null &&
      (!Number.isInteger(fields.userLimit) || fields.userLimit < 0 || fields.userLimit > 99)
    )
      throw new Error('User limit must be 0 to 99, or blank for unlimited.')
  }
  return { ...fields, name }
}
