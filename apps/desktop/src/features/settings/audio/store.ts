import { create } from 'zustand'
import { listen } from '@tauri-apps/api/event'
import { publishShortcuts, type Binding, type Snapshot } from '../shortcuts/store'
import { invokeBridge } from '../../../lib/tauri'
import { acceptReset } from '../settingsReset'

import type { AudioEnvironment } from '../../../lib/generated/AudioEnvironment'
import type { AudioPreferences } from '../../../lib/generated/AudioPreferences'
export type { AudioDevice } from '../../../lib/generated/AudioDevice'
export type { AudioEnvironment } from '../../../lib/generated/AudioEnvironment'
export type { AudioPreferences } from '../../../lib/generated/AudioPreferences'
export type DeviceKind = 'input' | 'output'

export function deviceMissing(env: AudioEnvironment, kind: DeviceKind, id: string | null) {
  return !env.devices.some((device) => device[kind] && (!id || device.id === id))
}

export function audioError(error: unknown) {
  return error && typeof error === 'object' && 'message' in error
    ? String(error.message)
    : String(error)
}

export const minThresholdDbfs = -96

export function dbfs(value: number) {
  return String(Math.round(value)).replace('-', '−') + ' dBFS'
}

export const defaults: AudioPreferences = {
  version: 1,
  input: null,
  inputChannel: 1,
  output: null,
  mode: 'ptt',
  binding: '',
  releaseMs: 150,
  threshold: -40,
  hangoverMs: 300,
  echo: false,
  noise: 'off',
  gain: false,
  apple: false,
  master: 100,
  cues: 100,
  attenuation: 0,
  jitterMin: 20,
  jitterMax: 200,
}
// Missing v0 fields inherit safe defaults; malformed/future records never enable a microphone.
export function migratePreferences(value: unknown): AudioPreferences {
  if (!value || typeof value !== 'object') return { ...defaults }
  const data = value as Partial<AudioPreferences>
  if (data.version !== undefined && data.version !== 0 && data.version !== 1)
    throw new Error('Audio settings are from a newer app version.')
  const result = { ...defaults }
  for (const key of Object.keys(defaults) as (keyof AudioPreferences)[]) {
    const v = data[key]
    if (
      typeof v === typeof defaults[key] ||
      ((key === 'input' || key === 'output') && typeof v === 'string')
    )
      Object.assign(result, { [key]: v })
  }
  result.version = 1
  const ranges = {
    inputChannel: [0, 64],
    releaseMs: [0, 2000],
    threshold: [minThresholdDbfs, 0],
    hangoverMs: [0, 5000],
    master: [0, 200],
    cues: [0, 100],
    attenuation: [0, 50],
    jitterMin: [20, 200],
    jitterMax: [20, 200],
  } as const
  for (const key of Object.keys(ranges) as (keyof typeof ranges)[]) {
    const [min, max] = ranges[key]
    const value = result[key]
    const whole = key !== 'inputChannel' || Number.isInteger(value)
    if (!Number.isFinite(value) || value < min || value > max || !whole) result[key] = defaults[key]
  }
  if (!['ptt', 'vad'].includes(result.mode)) result.mode = 'ptt'
  if (!['off', 'sonora', 'rnnoise'].includes(result.noise)) result.noise = 'off'
  if (result.jitterMin > result.jitterMax) {
    result.jitterMin = 20
    result.jitterMax = 200
  }
  return result
}
/** Inputs of the chosen microphone (`null` = system default), or `null` when unknown. */
export function inputCount(env: AudioEnvironment, input: string | null): number | null {
  const id = input ?? env.defaultInput
  return env.devices.find((d) => d.input && d.id === id)?.inputChannels ?? null
}
/** The input capture takes, as the device layer resolves it: one the device lacks is input 1. */
export function effectiveInput(choice: number, count: number | null): number {
  if (count === null) return choice
  if (choice === 0) return count > 1 ? 0 : 1
  return choice <= count ? choice : 1
}
export const useAudioStore = create<{ preferences: AudioPreferences; loaded: boolean }>(() => ({
  preferences: defaults,
  loaded: false,
}))
let saveRevision = 0
export async function environment({ publish = true } = {}) {
  const revision = saveRevision
  const result = await invokeBridge<AudioEnvironment>('audio_environment')
  // Device enumeration can finish after a newly applied talking mode.
  const preferences =
    revision === saveRevision
      ? migratePreferences(result.preferences)
      : useAudioStore.getState().preferences
  // Refreshing the device list during a headset check is local to its draft.
  if (publish) useAudioStore.setState({ preferences, loaded: true })
  return { ...result, preferences }
}
export const acknowledgeVoiceActivation = () => invokeBridge<void>('acknowledge_voice_activation')
export async function save(preferences: AudioPreferences, ptt?: Binding | null) {
  const next = ptt === undefined ? preferences : { ...preferences, binding: '' }
  const snapshot = await invokeBridge<Snapshot>('save_audio', {
    preferences: next,
    ...(ptt !== undefined && { ptt: { binding: ptt } }),
  })
  saveRevision++
  acceptReset('audio')
  if (ptt !== undefined) publishShortcuts(snapshot)
  useAudioStore.setState({ preferences: next, loaded: true })
}
export const audioLevel = () =>
  invokeBridge<[inputDbfs: number, activationDbfs: number | null]>('audio_level')
export const testAudio = (preferences: AudioPreferences, kind: string) =>
  invokeBridge<number>('test_audio', { preferences, kind })
export const stopAudioTest = () => invokeBridge<void>('stop_audio_test')
/** Live input level (dBFS) during a local test. */
export const onAudioLevel = (handler: (level: number) => void) =>
  listen<number>('ss://audio-level', (event) => handler(event.payload))
