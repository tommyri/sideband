import { create } from 'zustand'
import { invokeBridge } from '../../../lib/tauri'
export interface Binding {
  trigger: { key?: string; mouse?: string }
  modifiers?: { ctrl?: boolean; shift?: boolean; alt?: boolean; meta?: boolean }
  action?: string
}
export interface Preferences {
  ptt: Binding | null
  mute: Binding | null
  deafen: Binding | null
  sharing?: Binding | null
  portal: boolean
  allowEvdev: boolean
}
export interface Snapshot {
  legacyPtt?: { binding: Binding; label: string } | null
  backend?: string
  preferences: Preferences
  labels: string[]
  running: boolean
  capturing: boolean
  // Also true while macOS withholds keys from a running listener.
  suspended: boolean
  captureSupported: boolean
  mouse: boolean
  systemBinding: boolean
  permission: string | null
  limitations: string[]
  linux: boolean
  error: string
  events: string[]
}
export const empty: Preferences = {
  ptt: null,
  mute: null,
  deafen: null,
  portal: false,
  allowEvdev: false,
}
export const useShortcuts = create<{ snapshot: Snapshot | null }>(() => ({ snapshot: null }))
let saveRevision = 0
export function publishShortcuts(snapshot: Snapshot) {
  saveRevision++
  useShortcuts.setState({ snapshot })
}

export async function refreshShortcuts() {
  const revision = saveRevision
  const s = await invokeBridge<Snapshot>('input_snapshot')
  if (revision !== saveRevision) return useShortcuts.getState().snapshot ?? s
  useShortcuts.setState({ snapshot: s })
  return s
}
const shortcutKey = ({ trigger, modifiers: m }: Binding) =>
  JSON.stringify([trigger, !!m?.ctrl, !!m?.shift, !!m?.alt, !!m?.meta])
/** Deafening also mutes, so one shortcut for both only deafens. */
export const muteSharesDeafen = (p: Preferences) =>
  !!p.mute && !!p.deafen && shortcutKey(p.mute) === shortcutKey(p.deafen)
export function conflicts(p: Preferences) {
  return !!conflictWith(p, 'mute') || !!conflictWith(p, 'deafen') || sameTrigger(p.ptt, p.sharing)
}
const sameTrigger = (a?: Binding | null, b?: Binding | null) =>
  !!a && !!b && JSON.stringify(a.trigger) === JSON.stringify(b.trigger)
/** What else would fire with this action's shortcut, and whether it is the very same shortcut. */
export function conflictWith(p: Preferences, action: 'mute' | 'deafen') {
  const others: [string, Binding | null | undefined][] = [
    ['push-to-talk', p.ptt],
    ['pausing or resuming sharing', p.sharing],
    action === 'mute' ? ['deafen', p.deafen] : ['mute', p.mute],
  ]
  const own = p[action]
  for (const [name, other] of others) {
    if (!own || !other || !sameTrigger(own, other)) continue
    if ((name === 'mute' || name === 'deafen') && muteSharesDeafen(p)) continue
    return { name, same: shortcutKey(own) === shortcutKey(other) }
  }
}
export const suspendShortcuts = (suspended: boolean, revision: number) =>
  invokeBridge<void>('suspend_shortcuts', { suspended, revision })
export const captureShortcut = () =>
  invokeBridge<{ binding: Binding; label: string }>('capture_shortcut')
export const cancelShortcutCapture = () => invokeBridge<void>('cancel_shortcut_capture')
export async function saveShortcuts(preferences: Preferences) {
  const snapshot = await invokeBridge<Snapshot>('save_shortcuts', { preferences })
  publishShortcuts(snapshot)
  return snapshot
}
export const configureSystemShortcuts = () => invokeBridge<void>('configure_system_shortcuts')
