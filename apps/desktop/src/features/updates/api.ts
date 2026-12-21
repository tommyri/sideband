import { invokeBridge } from '../../lib/tauri'

export type UpdateStatus = {
  enabled: boolean
  version: string | null
  notes: string | null
  ready?: boolean
}
export type UpdateCall = { serverId: string; channelId: string }
export const checkUpdate = () => invokeBridge<UpdateStatus>('check_update')
export const downloadUpdate = (version: string) =>
  invokeBridge<void>('download_update', { version })
export const installUpdate = (version: string, leave: UpdateCall | null) =>
  invokeBridge<void>('install_update', { version, leave })

export type Channel = 'testing' | 'alpha'
export const getUpdateChannel = () => invokeBridge<Channel>('get_update_channel')
export const setUpdateChannel = (channel: Channel) =>
  invokeBridge<void>('set_update_channel', { channel })
