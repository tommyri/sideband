import { getCurrentWindow } from '@tauri-apps/api/window'
import { isTauri, invokeBridge } from '../../lib/tauri'
export interface Source {
  id: string
  label: string
  detail: string
  icon: string | null
  kind: 'display' | 'window' | 'portal'
}
export interface Share {
  server: string
  channel: string
  source: string
  state: string
  viewers: number
  renditions: string
  error: string | null
}
export interface Watching {
  label: string
  track: number
  popped: boolean
  state: string
}
export interface Snapshot {
  canShare: boolean
  tracks: { track: number; user: string; channel: string }[]
  share: Share | null
  watching: Watching[]
}
export const sources = () => invokeBridge<Source[]>('screen_sources')
export const preview = (source: string) => invokeBridge<string>('screen_preview', { source })
export const snapshot = (serverId: string) =>
  invokeBridge<Snapshot>('screen_snapshot', { serverId })
export const start = (
  serverId: string,
  channelId: string,
  source: string,
  preset: string,
  cursor: boolean,
) => invokeBridge<void>('start_screen_share', { serverId, channelId, source, preset, cursor })
export const stop = () => invokeBridge<void>('stop_screen_share')
export const watch = (serverId: string, trackId: number) =>
  invokeBridge<Watching>('open_stream_viewer', { serverId, trackId })

export type ViewerAction = 'stop' | 'popOut' | 'return' | 'fullscreen' | 'exitFullscreen' | 'title'
export const control = (label: string, action: ViewerAction, name?: string) =>
  invokeBridge<string>('viewer_action', { label, action, name })
export type VideoBounds = Pick<DOMRect, 'left' | 'top' | 'right' | 'bottom'>
export const position = (label: string, bounds: VideoBounds | null, pause: boolean) =>
  invokeBridge<void>('position_viewer', { label, bounds, pause })
export function message(error: unknown) {
  return error && typeof error === 'object' && 'message' in error
    ? String(error.message)
    : String(error)
}

export function popupLabel() {
  if (!isTauri() || location.hash !== '#viewer') return null
  const label = getCurrentWindow().label
  return label.startsWith('viewer-') ? label : null
}
