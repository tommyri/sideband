// What the picker remembers on this device (#99): each member's default skin
// tone and their recently used emoji on a server, newest first.
import { useMemo, useSyncExternalStore } from 'react'
import type { Recent, SkinTone } from './model'

/** Recently used keeps two rows of the grid. */
export const RECENT_LIMIT = 16

const key = (kind: 'skin-tone' | 'recent', server: string, user: string) =>
  `sideband.emoji.${kind}.${encodeURIComponent(server)}/${encodeURIComponent(user)}`

const listeners = new Set<() => void>()
const changed = () => listeners.forEach((listener) => listener())
const subscribe = (listener: () => void) => {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

function read(name: string): unknown {
  try {
    return JSON.parse(localStorage.getItem(name) ?? 'null')
  } catch {
    // Storage may be unavailable or hold something else.
    return null
  }
}
function write(name: string, value: unknown) {
  try {
    localStorage.setItem(name, JSON.stringify(value))
  } catch {
    // The choice still applies until the picker closes.
  }
  changed()
}

/**
 * The member's default skin tone on this device, 0 for none. The `:`
 * suggestions can read it too.
 */
export function defaultSkinTone(server: string, user: string): SkinTone {
  const tone = read(key('skin-tone', server, user))
  return typeof tone === 'number' && Number.isInteger(tone) && tone >= 0 && tone <= 5
    ? (tone as SkinTone)
    : 0
}
export function setDefaultSkinTone(server: string, user: string, tone: SkinTone) {
  write(key('skin-tone', server, user), tone)
}

export function recentEmoji(server: string, user: string): Recent[] {
  const saved = read(key('recent', server, user))
  return Array.isArray(saved)
    ? saved.filter((entry): entry is Recent => typeof entry === 'string' && /^[sc]:./.test(entry))
    : []
}
export function rememberEmoji(server: string, user: string, chosen: Recent) {
  const next = [chosen, ...recentEmoji(server, user).filter((entry) => entry !== chosen)]
  write(key('recent', server, user), next.slice(0, RECENT_LIMIT))
}

/** The default tone, kept current when it changes in any picker. */
export function useDefaultSkinTone(server: string, user: string) {
  return useSyncExternalStore(subscribe, () => defaultSkinTone(server, user))
}
/** Recently used, as a stable string so the snapshot compares equal. */
export function useRecentEmoji(server: string, user: string): Recent[] {
  const saved = useSyncExternalStore(subscribe, () => JSON.stringify(recentEmoji(server, user)))
  return useMemo(() => JSON.parse(saved) as Recent[], [saved])
}
