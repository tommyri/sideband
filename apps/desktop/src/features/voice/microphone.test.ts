import { act, cleanup, renderHook } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { invokeBridge } from '../../lib/tauri'
import { defaults, save, useAudioStore } from '../settings/audio/store'
import { empty, refreshShortcuts, useShortcuts, type Snapshot } from '../settings/shortcuts/store'
import { useMicrophoneGuidance, useTalkBinding } from './microphone'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => true }))
const key = { trigger: { key: 'KeyV' } }
const mouse = { trigger: { mouse: 'Mouse4' } }
const saved: Snapshot = {
  preferences: { ...empty, ptt: key },
  labels: ['V', 'Not bound', 'Not bound'],
  running: true,
  capturing: false,
  suspended: false,
  mouse: true,
  captureSupported: true,
  systemBinding: false,
  permission: null,
  limitations: [],
  linux: false,
  error: '',
  events: [],
}

afterEach(() => {
  cleanup()
  useShortcuts.setState({ snapshot: null })
  useAudioStore.setState({ preferences: defaults, loaded: false })
  vi.resetAllMocks()
})

it('never opens a local gate, even with a saved legacy key and a missing or paused listener', () => {
  useAudioStore.setState({ preferences: { ...defaults, binding: 'Space' }, loaded: true })
  const { result } = renderHook(() => ({ binding: useTalkBinding(), mic: useMicrophoneGuidance() }))
  function update(snapshot: Snapshot) {
    act(() => useShortcuts.setState({ snapshot }))
    return result.current
  }
  expect(result.current.binding.kind).toBe('loading')
  expect(update({ ...saved, preferences: empty }).binding.kind).toBe('missing')
  const legacyPtt = { binding: { trigger: { key: 'Space' } }, label: 'Space' }
  expect(update({ ...saved, preferences: empty, legacyPtt }).binding.kind).toBe('review')
  expect(result.current.mic.needsKey).toBe(true)
  expect(update({ ...saved, legacyPtt }).binding).toEqual({ kind: 'global', label: 'V' })
  expect(update({ ...saved, running: false }).binding.kind).toBe('unavailable')
  expect(result.current.mic.needsKey).toBe(false)
  expect(update({ ...saved, capturing: true }).binding.kind).toBe('paused')
  expect(update({ ...saved, suspended: true }).binding.kind).toBe('paused')
  expect(
    update({ ...saved, systemBinding: true, preferences: { ...empty, portal: true } }).binding,
  ).toEqual({ kind: 'global', label: 'your system shortcut' })
})

it('publishes an accepted key and delay together and ignores an older listener poll', async () => {
  const preferences = { ...defaults, binding: 'Space' }
  useAudioStore.setState({ preferences, loaded: true })
  useShortcuts.setState({ snapshot: saved })
  let resolve!: (value: Snapshot) => void
  const poll = new Promise<Snapshot>((finish) => {
    resolve = finish
  })
  const next = {
    ...saved,
    preferences: { ...empty, ptt: mouse },
    labels: ['Mouse 4', 'Not bound', 'Not bound'],
  }
  vi.mocked(invokeBridge).mockReturnValueOnce(poll).mockResolvedValueOnce(next)
  const older = refreshShortcuts()
  await save({ ...preferences, releaseMs: 350 }, mouse)
  expect(invokeBridge).toHaveBeenLastCalledWith('save_audio', {
    preferences: { ...defaults, releaseMs: 350 },
    ptt: { binding: mouse },
  })
  resolve(saved)
  expect(await older).toBe(next)
  expect(useShortcuts.getState().snapshot).toBe(next)
  expect(useAudioStore.getState().preferences).toMatchObject({ releaseMs: 350, binding: '' })
})

it('keeps a working binding, devices and delay on failed apply', async () => {
  useAudioStore.setState({ preferences: defaults, loaded: true })
  useShortcuts.setState({ snapshot: saved })
  vi.mocked(invokeBridge).mockRejectedValueOnce(new Error('Permission needed'))
  await expect(save({ ...defaults, input: 'usb', releaseMs: 350 }, mouse)).rejects.toThrow(
    'Permission needed',
  )
  expect(useShortcuts.getState().snapshot).toBe(saved)
  expect(useAudioStore.getState().preferences).toBe(defaults)
})
