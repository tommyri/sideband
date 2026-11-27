import { invokeBridge } from '../../lib/tauri'

export type UpdateStatus = { enabled: boolean; version: string | null; notes: string | null }
export const checkUpdate = () => invokeBridge<UpdateStatus>('check_update')
export const installUpdate = () => invokeBridge<void>('install_update')

export type Channel = 'testing' | 'alpha'
export const getUpdateChannel = () => invokeBridge<Channel>('get_update_channel')
export const setUpdateChannel = (channel: Channel) =>
  invokeBridge<void>('set_update_channel', { channel })
