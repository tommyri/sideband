import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { listen } from '@tauri-apps/api/event'
import { invokeBridge } from '../../../lib/tauri'
import { useVoiceStore } from '../../voice/store'
import { AudioSettings } from './AudioSettings'
import { HeadsetCheck } from './HeadsetCheck'
import { useHeadsetOffer } from './headsetOffer'
import { defaults, useAudioStore, type AudioEnvironment } from './store'

vi.mock('../../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => false }))
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }))

const env: AudioEnvironment = {
  preferences: defaults,
  devices: [
    { id: 'mic', name: 'Microphone', input: true, output: false, inputChannels: 1 },
    { id: 'speakers', name: 'Speakers', input: false, output: true, inputChannels: null },
    { id: 'usb', name: 'USB headset', input: true, output: true, inputChannels: 1 },
  ],
  defaultInput: 'mic',
  defaultOutput: 'speakers',
  microphone: 'Unknown',
  apple: false,
  sonora: false,
  rnnoise: false,
  mouse: true,
  systemBinding: false,
  openMicrophoneRemoved: false,
  permission: null,
  limitations: [],
}
const bridge = vi.mocked(invokeBridge)
const close = vi.fn()
const complete = vi.fn()
const button = (name: string) => screen.getByRole('button', { name })
const device = (name: string) => screen.getByRole('combobox', { name })
const commands = () => bridge.mock.calls.map(([name]) => name)
function useDevices(next: AudioEnvironment) {
  bridge.mockImplementation(async (command) => (command === 'audio_environment' ? next : undefined))
}
async function open() {
  const result = render(<HeadsetCheck onClose={close} onComplete={complete} />)
  await screen.findByLabelText('Output device')
  return result
}
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  useAudioStore.setState({ preferences: defaults, loaded: true })
  useVoiceStore.setState({ active: null })
  useHeadsetOffer.setState(true)
  useDevices(env)
})
afterEach(() => {
  cleanup()
  vi.useRealTimers()
  vi.clearAllMocks()
})

it('opens without capture, previews only the selected output and leaves choices untouched on cancel', async () => {
  useDevices({ ...env, microphone: 'Denied' })
  await open()
  expect(device('Output device')).toHaveFocus()
  expect(device('Output device')).toHaveDisplayValue('System default · Speakers')
  expect(screen.getByText(/Allow microphone access/)).toBeVisible()
  expect(commands()).toEqual(['audio_environment'])
  fireEvent.change(device('Output device'), { target: { value: 'usb' } })
  fireEvent.click(button('Play test sound'))
  await screen.findByText(/Did you hear it/)
  expect(bridge).toHaveBeenCalledWith('test_audio', {
    kind: 'output',
    preferences: { ...defaults, output: 'usb' },
  })
  expect(listen).not.toHaveBeenCalled()
  fireEvent.click(button('Cancel'))
  expect(close).toHaveBeenCalledOnce()
  expect(complete).not.toHaveBeenCalled()
  expect(commands()).not.toContain('save_audio')
  expect(useAudioStore.getState().preferences).toEqual(defaults)
})

it('meters the selected input without loopback and waits for release before Apply', async () => {
  await open()
  fireEvent.change(device('Microphone'), { target: { value: 'usb' } })
  let release!: () => void
  bridge.mockReturnValueOnce(new Promise(() => {}))
  fireEvent.click(button('Test microphone'))
  expect(bridge).toHaveBeenLastCalledWith('test_audio', {
    kind: 'meter',
    preferences: { ...defaults, input: 'usb' },
  })
  const [name, send] = vi.mocked(listen).mock.calls[0]!
  expect(name).toBe('ss://audio-level')
  act(() => send({ event: name, id: 1, payload: -21 }))
  expect(screen.getByRole('meter')).toHaveAttribute('aria-valuenow', '-21')
  expect(screen.getByText(/Input detected/)).toBeVisible()
  bridge.mockReturnValueOnce(
    new Promise<void>((resolve) => {
      release = resolve
    }),
  )
  fireEvent.click(button('Apply'))
  expect(commands().at(-1)).toBe('stop_audio_test')
  expect(commands()).not.toContain('save_audio')
  await act(async () => release())
  expect(commands().at(-1)).toBe('save_audio')
  expect(complete).toHaveBeenCalledOnce()
  expect(useAudioStore.getState().preferences.input).toBe('usb')
})

it('stops when a device changes and never reopens the microphone without a click', async () => {
  await open()
  let stopped!: () => void
  bridge.mockReturnValueOnce(
    new Promise((_, reject) => {
      stopped = () => reject({ code: 'audio_test_stopped' })
    }),
  )
  fireEvent.click(button('Test microphone'))
  fireEvent.change(device('Output device'), { target: { value: 'usb' } })
  expect(commands().at(-1)).toBe('stop_audio_test')
  await act(async () => stopped())
  expect(button('Test microphone')).toBeEnabled()
  expect(commands().filter((c) => c === 'test_audio')).toHaveLength(1)
  expect(commands()).not.toContain('save_audio')
})

it('keeps key capture and conflicts local until a successful explicit Apply', async () => {
  await open()
  const key = button('Set up key')
  fireEvent.click(key)
  expect(button('Done')).toBeDisabled()
  fireEvent.keyDown(key, { key: 'Escape', code: 'Escape' })
  expect(close).not.toHaveBeenCalled()
  fireEvent.click(key)
  fireEvent.keyDown(key, { key: ' ', code: 'Space' })
  expect(button('Space')).toBeVisible()
  expect(screen.getByText(/Hold Space to speak/)).toBeVisible()
  expect(commands()).toEqual(['audio_environment'])
  bridge.mockRejectedValueOnce({ message: 'That key is used to pause or resume sharing.' })
  fireEvent.click(button('Apply'))
  expect(await screen.findByRole('alert')).toHaveTextContent('That key is used')
  expect(complete).not.toHaveBeenCalled()
  expect(useAudioStore.getState().preferences.binding).toBe('')
  fireEvent.click(button('Space'))
  fireEvent.pointerDown(key, { button: 4 })
  fireEvent.click(button('Apply'))
  await waitFor(() => expect(complete).toHaveBeenCalledOnce())
  expect(useAudioStore.getState().preferences.binding).toBe('Mouse4')
})

it('reports silence, denied access and lost devices, and only retries on request', async () => {
  await open()
  bridge.mockResolvedValueOnce(-96)
  fireEvent.click(button('Test microphone'))
  await screen.findByRole('button', { name: 'Test microphone' })
  expect(screen.getByText(/No sound yet/)).toBeVisible()
  bridge.mockRejectedValueOnce({ code: 'microphone_denied' })
  fireEvent.click(button('Test microphone'))
  await screen.findByText(/Allow microphone access/)
  bridge.mockRejectedValueOnce({ code: 'audio_device_unavailable' })
  fireEvent.click(button('Test microphone'))
  await screen.findByText(/Reconnect the headset/)
  expect(commands()).toEqual(['audio_environment', 'test_audio', 'test_audio', 'test_audio'])
  fireEvent.click(button('Done'))
  await waitFor(() => expect(complete).toHaveBeenCalledOnce())
  expect(commands()).not.toContain('save_audio')
})

it('allows device recovery on the same panel without starting a test', async () => {
  vi.useFakeTimers()
  useDevices({ ...env, devices: [], preferences: { ...defaults, mode: 'vad' } })
  await act(async () => {
    render(<HeadsetCheck onClose={close} onComplete={complete} />)
  })
  expect(button('Test microphone')).toBeDisabled()
  expect(button('Play test sound')).toBeDisabled()
  expect(screen.getByText('Voice activation')).toBeVisible()
  expect(screen.queryByText('Set up key')).toBeNull()
  useDevices({ ...env, preferences: { ...defaults, mode: 'vad' } })
  await act(async () => vi.advanceTimersByTimeAsync(3000))
  expect(button('Test microphone')).toBeEnabled()
  expect(button('Play test sound')).toBeEnabled()
  expect(commands()).toEqual(['audio_environment', 'audio_environment'])
})

it('returns focus to Audio, cancels active tests on Escape and applies only the headset choices', async () => {
  render(<AudioSettings close={vi.fn()} />)
  const opener = await screen.findByRole('button', { name: 'Check your headset' })
  const dialog = () => screen.getByRole('dialog', { name: 'Check your headset' })
  fireEvent.click(opener)
  await screen.findByText(/Microphone off/)
  bridge.mockReturnValueOnce(new Promise(() => {}))
  fireEvent.click(button('Test microphone'))
  fireEvent(dialog(), new Event('cancel', { cancelable: true }))
  expect(commands().at(-1)).toBe('stop_audio_test')
  expect(opener).toHaveFocus()
  expect(useHeadsetOffer.getState()).toBe(true)
  fireEvent.click(opener)
  fireEvent.change(await within(dialog()).findByLabelText('Microphone'), {
    target: { value: 'usb' },
  })
  fireEvent.click(button('Apply'))
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  expect(device('Microphone')).toHaveValue('usb')
  expect(opener).toHaveFocus()
  expect(useHeadsetOffer.getState()).toBe(false)
})

it('releases the test if a call starts and never reopens it after leaving voice', async () => {
  render(<AudioSettings close={vi.fn()} />)
  fireEvent.click(await screen.findByRole('button', { name: 'Check your headset' }))
  await screen.findByText(/Microphone off/)
  bridge.mockReturnValueOnce(new Promise(() => {}))
  fireEvent.click(button('Test microphone'))
  const active = {
    serverId: 'night',
    channelId: 'green',
    ready: true,
    muted: true,
    deafened: false,
  }
  act(() => useVoiceStore.setState({ active }))
  expect(screen.queryByRole('dialog')).toBeNull()
  expect(commands().at(-1)).toBe('stop_audio_test')
  expect(useVoiceStore.getState().active).toEqual(active)
  act(() => useVoiceStore.setState({ active: null }))
  expect(screen.queryByRole('dialog')).toBeNull()
  expect(commands().filter((c) => c === 'test_audio')).toHaveLength(1)
})

it('keeps unrelated Advanced audio edits pending when applying headset changes', async () => {
  render(<AudioSettings close={vi.fn()} />)
  fireEvent.click(await screen.findByRole('button', { name: 'Advanced audio' }))
  fireEvent.click(screen.getByText('More audio controls'))
  fireEvent.change(screen.getByLabelText('Master volume (%)'), { target: { value: '25' } })
  fireEvent.click(button('Back to audio'))
  fireEvent.click(button('Check your headset'))
  const panel = within(screen.getByRole('dialog'))
  fireEvent.change(await panel.findByLabelText('Output device'), { target: { value: 'usb' } })
  fireEvent.click(panel.getByRole('button', { name: 'Apply' }))
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  expect(bridge).toHaveBeenLastCalledWith('save_audio', {
    preferences: { ...defaults, output: 'usb' },
  })
  fireEvent.click(button('Advanced audio'))
  expect(screen.getByLabelText('Master volume (%)')).toHaveValue('25')
})
