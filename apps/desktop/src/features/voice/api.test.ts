import { afterEach, expect, test, vi } from 'vitest'
import { invokeBridge } from '../../lib/tauri'
import { deviceRouteText, voiceControl } from './api'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../testing/report', () => ({ record: vi.fn() }))

afterEach(() => vi.mocked(invokeBridge).mockReset())

test.each(['mute', 'deafen'] as const)(
  'forwards %s directly without a local transmit gate',
  async (action) => {
    vi.mocked(invokeBridge).mockResolvedValue(undefined)
    await voiceControl(action, true)
    expect(invokeBridge).toHaveBeenCalledWith('voice_control', { action, enabled: true })
  },
)

test('the device indicator names what is missing or on the fallback and clears on recovery', () => {
  expect(deviceRouteText('wanted', 'wanted')).toBe('')
  expect(deviceRouteText('missing', 'wanted')).toBe('Microphone disconnected. Reconnecting…')
  expect(deviceRouteText('wanted', 'fallback')).toBe(
    'Audio output unavailable; using the system default.',
  )
  expect(deviceRouteText('fallback', 'missing')).toBe(
    'Microphone unavailable; using the system default. Audio output disconnected. Reconnecting…',
  )
  expect(deviceRouteText('missing', 'missing')).toBe('Audio devices disconnected. Reconnecting…')
})
