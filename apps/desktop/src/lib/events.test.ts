import { beforeAll, beforeEach, expect, it, vi } from 'vitest'
import type { AppEvent } from './bindings'
import type { DeviceRoutePayload } from './generated/DeviceRoutePayload'
import type { VoiceDevicePayload } from './generated/VoiceDevicePayload'
import { subscribeToClientEvents } from './events'
import { useVoiceStore } from '../features/voice/store'
import { empty, useShortcuts, type Snapshot } from '../features/settings/shortcuts/store'
import { invokeBridge } from './tauri'

const handlers = vi.hoisted(() => new Map<string, (event: { payload: unknown }) => void>())
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (name: string, handler: (event: { payload: unknown }) => void) => {
    handlers.set(name, handler)
    return () => handlers.delete(name)
  },
}))
vi.mock('./tauri', () => ({ isTauri: () => true, invokeBridge: vi.fn() }))

function device(state: VoiceDevicePayload) {
  const payload: AppEvent = {
    serverId: 'a',
    occurredAtMs: 0,
    event: { kind: 'voiceDevice', state },
  }
  handlers.get('ss://event')!({ payload })
}
const routes = (capture: DeviceRoutePayload, playback: DeviceRoutePayload) =>
  device({ kind: 'routes', capture, playback })
const notice = () => useVoiceStore.getState().deviceNotice

beforeAll(async () => {
  await subscribeToClientEvents()
})
beforeEach(() => {
  useVoiceStore.setState(useVoiceStore.getInitialState())
})

it.each<VoiceDevicePayload>([
  { kind: 'unavailable', message: 'audio device error' },
  { kind: 'permissionDenied' },
])('clears a $kind notice once every device is open again', (failure) => {
  routes('wanted', 'wanted')
  device(failure)
  expect(notice()).not.toBe('')
  routes('missing', 'missing')
  expect(notice()).not.toBe('')
  // One direction is back; the other is still being retried.
  routes('wanted', 'missing')
  expect(notice()).not.toBe('')
  routes('wanted', 'wanted')
  expect(notice()).toBe('')
})

it('lets the fallback line replace the failure it recovered from', () => {
  device({ kind: 'unavailable', message: 'audio device error' })
  routes('wanted', 'fallback')
  expect(notice()).toBe('')
  expect(useVoiceStore.getState().deviceRoute).toBe(
    'Audio output unavailable; using the system default.',
  )
})

it('keeps a notice about an open microphone when a route changes', () => {
  device({ kind: 'unavailable', message: 'audio device error' })
  device({ kind: 'silentInput', permission_denied: false })
  routes('wanted', 'wanted')
  expect(notice()).toContain('sending silence')
})

it('closes the notice about a silent microphone once it is heard', () => {
  device({ kind: 'silentInput', permission_denied: false })
  device({ kind: 'inputHeard', low_quality: false })
  expect(notice()).toBe('')
})

it('keeps the hands-free notice until a better microphone is heard', () => {
  device({ kind: 'lowQualityInput', sample_rate: 16_000 })
  device({ kind: 'inputHeard', low_quality: true })
  expect(notice()).toContain('hands-free')
  // Silence is the worse of the two. The mode is still true after it.
  device({ kind: 'silentInput', permission_denied: false })
  expect(notice()).toContain('sending silence')
  device({ kind: 'inputHeard', low_quality: true })
  expect(notice()).toContain('hands-free')
  device({ kind: 'inputHeard', low_quality: false })
  expect(notice()).toBe('')
})

it('keeps a failure to open a device when the microphone is heard', () => {
  device({ kind: 'unavailable', message: 'audio device error' })
  device({ kind: 'inputHeard', low_quality: false })
  expect(notice()).toBe('audio device error')
})

it('closes a microphone notice when Apple voice processing takes over', () => {
  device({ kind: 'silentInput', permission_denied: false })
  device({ kind: 'appleVoiceProcessing', microphone_mode: 'standard' })
  expect(notice()).toBe('')
})

it.each<VoiceDevicePayload>([
  { kind: 'silentInput', permission_denied: false },
  { kind: 'lowQualityInput', sample_rate: 8_000 },
])('closes a $kind notice on leaving voice, not while switching', (state) => {
  const active = {
    playbackSession: 'one',
    serverId: 'a',
    channelId: 'room',
    muted: false,
    deafened: false,
    ready: true,
  }
  useVoiceStore.setState({ active })
  device(state)
  const joining = {
    serverId: 'a',
    channelId: 'other',
    name: 'Other',
    moved: false,
    left: true,
    shown: true,
    slow: false,
  }
  useVoiceStore.setState({ joining })
  useVoiceStore.setState({ active: null })
  useVoiceStore.setState({ active: { ...active, channelId: 'other' }, joining: null })
  expect(notice()).not.toBe('')
  useVoiceStore.setState({ active: null })
  expect(notice()).toBe('')
})

it('keeps the reason why no device opened after leaving voice', () => {
  device({ kind: 'permissionDenied' })
  useVoiceStore.setState({ joining: null, active: null })
  expect(notice()).toContain('Microphone access was denied')
})

it('reads the shortcut state again as soon as a pause begins or ends', async () => {
  const snapshot: Snapshot = {
    preferences: { ...empty, ptt: { trigger: { key: 'KeyV' } } },
    labels: ['V'],
    running: true,
    capturing: false,
    suspended: false,
    captureSupported: true,
    mouse: true,
    systemBinding: false,
    permission: null,
    limitations: [],
    linux: false,
    error: '',
    events: [],
  }
  useShortcuts.setState({ snapshot })
  for (const suspended of [true, false]) {
    vi.mocked(invokeBridge).mockResolvedValueOnce({ ...snapshot, suspended })
    handlers.get('ss://shortcuts')!({ payload: null })
    await vi.waitFor(() => expect(useShortcuts.getState().snapshot?.suspended).toBe(suspended))
    expect(invokeBridge).toHaveBeenLastCalledWith('input_snapshot')
  }
})
