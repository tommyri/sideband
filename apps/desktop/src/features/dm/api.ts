import { invokeBridge } from '../../lib/tauri'
import { loadDmPage } from '../../lib/api'
import type { DmAction } from '../../lib/generated/DmAction'
import type { DmResult } from '../../lib/generated/DmResult'
import { refreshVoice, useVoiceStore } from '../voice/store'

export const dmAction = (serverId: string, action: DmAction) =>
  invokeBridge<DmResult>('dm_action', { serverId, action })
export async function openDm(server: string, user: string) {
  const result = await dmAction(server, { kind: 'create', userIds: [user], name: '' })
  await refreshVoice(server)
  useVoiceStore.getState().select(server, result.channelId)
}
// Load the next page of older conversations, then reread the server view,
// which lists them. Resolves to whether more remain.
const paging = new Map<string, Promise<void>>()
export function loadOlderDms(server: string, user: string) {
  const key = JSON.stringify([server, user])
  const active = paging.get(key)
  if (active) return active
  const request = loadDmPage(server)
    .then(() => refreshVoice(server))
    .finally(() => paging.delete(key))
  paging.set(key, request)
  return request
}
