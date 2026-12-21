import { useAppStore } from '../../store/app-store'
import { membership, type StartupTarget } from '../startup/preference'
import { buildIdentity } from '../testing/api'
import { useVoiceStore } from '../voice/store'
import type { UpdateCall } from './api'

const key = 'sideband.updateReturn'
export type VoiceReturn = UpdateCall &
  StartupTarget & {
    room: string
    version: string
    created: number
    deafened: boolean
  }

export function forgetReturn() {
  try {
    localStorage.removeItem(key)
  } catch {
    // Storage can be unavailable. Never prevent an update for this hint.
  }
}

// Windows may exit inside the installer. Save the hint before handing off.
export function rememberReturn({ serverId, channelId }: UpdateCall, version: string) {
  forgetReturn()
  const { views, active } = useVoiceStore.getState()
  const view = views[serverId]
  const server = useAppStore.getState().servers.find((s) => s.id === serverId)
  const room = view?.channels.find((c) => c.id === channelId)?.name
  const userId = view?.ownUserId
  const profileId =
    view?.ownIdentity?.profileId ??
    server?.connectedProfileId ??
    server?.profileSelection?.memberships.find((m) => m.userId === userId)?.profileId
  if (
    !room ||
    !userId ||
    !profileId ||
    active?.serverId !== serverId ||
    active.channelId !== channelId
  )
    return
  const hint: VoiceReturn = {
    serverId,
    channelId,
    room,
    userId,
    profileId,
    version,
    created: Date.now(),
    deafened: active.deafened,
  }
  try {
    localStorage.setItem(key, JSON.stringify(hint))
  } catch {
    // No room credentials or startup preferences are changed.
  }
}

// Consume once in the main window, after the saved server directory loads.
export async function takeReturn(): Promise<VoiceReturn | null> {
  try {
    const raw = localStorage.getItem(key)
    if (!raw) return null
    localStorage.removeItem(key)
    const hint: VoiceReturn = JSON.parse(raw)
    if (
      ![hint.serverId, hint.profileId, hint.userId, hint.channelId, hint.room, hint.version].every(
        (v) => typeof v === 'string' && v.length,
      ) ||
      typeof hint.deafened !== 'boolean' ||
      !Number.isFinite(hint.created) ||
      hint.created > Date.now() ||
      Date.now() - hint.created > 15 * 60 * 1000 ||
      !useAppStore.getState().servers.some((s) => membership(s, hint))
    )
      return null
    return (await buildIdentity()).version === hint.version ? hint : null
  } catch {
    return null
  }
}
