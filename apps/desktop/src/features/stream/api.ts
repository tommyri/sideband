import { getCurrentWindow } from '@tauri-apps/api/window'
import { isTauri, invokeBridge } from '../../lib/tauri'
export type Preset = '720p30' | '1080p30' | '1080p60' | '1440p30' | '1440p60'
export type Playback = 'auto' | 'dataSaver' | 'preferFull'
export interface Level {
  height: number
  fps: number
}
export type EncoderProbe = {
  preset: Preset
  backend: 'hardware' | 'software'
  result: 'supported' | 'unavailable' | 'timeout' | 'failed'
  elapsedMs: number
}
export interface Advice {
  probes: EncoderProbe[]
  available: Preset[]
  recommended: Preset | null
  uploadBps: number | null
}
export function caption(preset: Preset) {
  return preset.replace('p', 'p · ') + ' FPS'
}
export function remember(server: string, preset: Preset, cursor: boolean) {
  try {
    localStorage.setItem('sideband.share.' + server, JSON.stringify({ preset, cursor }))
  } catch {
    /* Preferences are optional on this device. */
  }
}
export interface Source {
  keepSound?: boolean
  reselected?: boolean
  sound: boolean
  quality: Advice
  id: string
  label: string
  detail: string
  icon: string | null
  kind: 'display' | 'window' | 'portal'
}
export interface Share {
  previewError?: string | null
  reason?: 'minimized' | 'access' | 'closed' | 'failed' | null
  pauseOrigin?: 'minimized' | 'interrupted' | 'user' | null
  resumeSound?: boolean
  resumePreset?: Preset | null
  id: string
  display: boolean
  sound: 'on' | 'off' | 'lost' | 'denied' | 'restricted'

  quality: Advice
  preset: Preset
  cursor: boolean
  fps: number
  bitrate: number
  limit: 'upload' | 'viewers' | 'recovering' | null
  server: string
  channel: string
  source: string
  state: string
  viewers: number
  renditions: string
  error: string | null
}
export interface ShareMix {
  volume: number
  muted: boolean
  lowerDuringSpeech: boolean
}
export type Sound = ShareMix & { deafened: boolean }
export const viewerSound = (label: string, mix?: ShareMix) =>
  invokeBridge<Sound | null>('viewer_sound', { label, mix })

export interface ViewerPlayback {
  state: 'connecting' | 'playing' | 'reconnecting' | 'paused' | 'private'
  pictureReady: boolean
  sound: Sound | null
}
export interface Watching extends ViewerPlayback {
  quality: Playback
  tileLimited: boolean
  receivingLow: boolean
  full: Level | null
  low: Level | null
  received: Level | null
  label: string
  track: number
  popped: boolean
}
export interface Snapshot {
  canShare: boolean
  tracks: { paused?: boolean; track: number; user: string; channel: string }[]
  share: Share | null
  watching: Watching[]
}
export const sources = (
  serverId: string,
  refresh: boolean,
  retry?: string,
  previousShare?: string,
) => invokeBridge<Source[]>('screen_sources', { serverId, refresh, retry, previousShare })
export const change = (serverId: string, id: string, preset: Preset) =>
  invokeBridge<void>('change_share_quality', { serverId, id, preset })
export const playback = (label: string, quality: Playback) =>
  invokeBridge<void>('playback_quality', { label, quality })
export const preview = (source: string) => invokeBridge<string>('screen_preview', { source })
export const snapshot = (serverId: string) =>
  invokeBridge<Snapshot>('screen_snapshot', { serverId })
export const start = (
  serverId: string,
  channelId: string,
  source: string,
  preset: string,
  cursor: boolean,
  sound: boolean,
) =>
  invokeBridge<void>('start_screen_share', { serverId, channelId, source, preset, cursor, sound })
export type Replacement = { source: string; preset: Preset; cursor: boolean; sound: boolean }
export const cancelChange = (id: string) => invokeBridge<void>('cancel_share_change', { id })
export const privacy = (id: string, paused: boolean, replacement?: Replacement) =>
  invokeBridge<Share>('share_privacy', { id, paused, replacement })
export const popupPlayback = (label: string) =>
  invokeBridge<ViewerPlayback>('popup_playback', { label })
export const stopSound = (id: string) => invokeBridge<void>('stop_share_sound', { id })
export const stop = () => invokeBridge<void>('stop_screen_share')
export const watch = (serverId: string, trackId: number) =>
  invokeBridge<Watching>('open_stream_viewer', { serverId, trackId })

export type ViewerAction =
  'select' | 'stop' | 'popOut' | 'return' | 'fullscreen' | 'exitFullscreen' | 'title'
export const control = (label: string, action: ViewerAction, name?: string) =>
  invokeBridge<string>('viewer_action', { label, action, name })
export type VideoBounds = Pick<DOMRect, 'left' | 'top' | 'right' | 'bottom'>
export const position = (
  label: string,
  bounds: VideoBounds | null,
  pause: boolean,
  tile: boolean,
) => invokeBridge<void>('position_viewer', { label, bounds, pause, tile })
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
