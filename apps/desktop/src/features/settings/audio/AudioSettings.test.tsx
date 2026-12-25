import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { listen } from '@tauri-apps/api/event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defaults, environment, migratePreferences, save, useAudioStore } from './store'
import { AudioSettings } from './AudioSettings'
import { invokeBridge } from '../../../lib/tauri'
import { useVoiceStore } from '../../voice/store'
import { empty, useShortcuts, type Snapshot } from '../shortcuts/store'
import { SettingsWindow } from '../SettingsWindow'
import { closeSettings, openSettings } from '../navigation'
import { ServerHome } from '../../onboarding/ServerHome'
import { useAppStore } from '../../../store/app-store'
vi.mock('../../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => false }))
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }))
const env = {
  preferences: { ...defaults, binding: 'Space' },
  devices: [
    { id: 'mic', name: 'USB microphone', input: true, output: false, inputChannels: 2 },
    { id: 'desk', name: 'Desk interface', input: true, output: true, inputChannels: 8 },
    { id: 'headset', name: 'Headset', input: true, output: false, inputChannels: 1 },
    { id: 'virtual', name: 'Virtual cable', input: true, output: false, inputChannels: null },
  ],
  defaultInput: 'mic',
  defaultOutput: 'desk',
  microphone: 'Granted',
  apple: true,
  sonora: false,
  rnnoise: true,
  mouse: false,
  systemBinding: false,
  permission: 'Input Monitoring',
  limitations: [],
}
const snapshot: Snapshot = {
  preferences: { ...empty, ptt: { trigger: { key: 'Space' } } },
  labels: ['Space'],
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
const button = (name: string) => screen.getByRole('button', { name })
beforeEach(() => {
  useShortcuts.setState({ snapshot })
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  useVoiceStore.setState({ active: null })
  useAudioStore.setState({ preferences: defaults })
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'audio_environment' ? env : command === 'input_snapshot' ? snapshot : undefined,
  )
})
afterEach(() => {
  cleanup()
  closeSettings()
  vi.clearAllMocks()
})
async function expand(label = 'Microphone processing') {
  const more = await screen.findByText(label, { selector: 'summary' })
  const advanced = screen.queryByRole('button', { name: 'Advanced audio' })
  if (advanced) fireEvent.click(advanced)
  if (!more.closest('details')?.open) fireEvent.click(more)
}

describe('audio preferences', () => {
  it.each([
    ['Pick your microphone and output', 'combobox', 'Microphone'],
    ['Choose a push-to-talk key or voice activation', 'button', 'Push-to-talk'],
  ])(
    'opens the control named by the setup link "%s" after devices load',
    async (link, role, control) => {
      useAppStore.setState({
        servers: [
          {
            id: 'a',
            label: 'Friends',
            host: 'localhost',
            port: 443,
            httpsPort: 443,
            unread: 0,
            status: { kind: 'disconnected' },
          },
        ],
        selectedServerId: 'a',
      })
      let finishLoading!: (value: typeof env) => void
      vi.mocked(invokeBridge).mockReturnValueOnce(
        new Promise((resolve) => {
          finishLoading = resolve
        }),
      )
      render(
        <>
          <ServerHome />
          <SettingsWindow />
        </>,
      )
      fireEvent.click(screen.getByText('Audio setup', { selector: 'summary' }))
      const opener = screen.getByRole('button', { name: link })
      fireEvent.click(opener)
      expect(screen.getByText('Loading audio devices…')).toBeInTheDocument()
      finishLoading(env)
      expect(await screen.findByRole(role, { name: control })).toHaveFocus()
      await expand()
      const refresh = screen.getByRole('button', { name: 'Refresh devices' })
      refresh.focus()
      fireEvent.click(refresh)
      await screen.findByText('Device list refreshed.')
      expect(refresh).toHaveFocus()
      fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
      expect(opener).toHaveFocus()
    },
  )
  it('focuses the setting that controls the system microphone when Apple processing locks device choices', async () => {
    vi.mocked(invokeBridge).mockResolvedValue({ ...env, preferences: { ...defaults, apple: true } })
    render(<AudioSettings initialFocus="microphone" close={() => {}} />)
    expect(await screen.findByLabelText('Microphone')).toBeDisabled()
    expect(screen.getByLabelText('Use Apple voice processing')).toHaveFocus()
  })
  it('starts a local mic check on request and treats an intentional stop as completion', async () => {
    let stop!: () => void
    vi.mocked(invokeBridge).mockImplementation(async (command) => {
      if (command === 'audio_environment') return env
      if (command === 'test_audio')
        return new Promise((_, reject) => {
          stop = () => reject({ code: 'audio_test_stopped', message: 'Audio test stopped' })
        })
      if (command === 'stop_audio_test') stop()
    })
    const { unmount } = render(<AudioSettings close={() => {}} />)
    const check = await screen.findByRole('button', { name: 'Test microphone' })
    expect(screen.getByText(/Tests stay on this computer/)).toBeVisible()
    expect(invokeBridge).not.toHaveBeenCalledWith('test_audio', expect.anything())
    expect(invokeBridge).not.toHaveBeenCalledWith('audio_level')
    fireEvent.click(check)
    expect(invokeBridge).toHaveBeenCalledWith('test_audio', {
      preferences: env.preferences,
      kind: 'meter',
    })
    fireEvent.click(screen.getByRole('button', { name: 'Stop test' }))
    expect(await screen.findByText('Test stopped. Your microphone is off.')).toBeVisible()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    unmount()
    expect(
      vi.mocked(invokeBridge).mock.calls.filter(([cmd]) => cmd === 'stop_audio_test'),
    ).toHaveLength(1)
  })
  it('shares one local test and compares the mic to the draft without transmitting', async () => {
    const preferences = { ...env.preferences, mode: 'vad' }
    let stop!: () => void
    vi.mocked(invokeBridge).mockImplementation(async (command) => {
      if (command === 'audio_environment') return { ...env, preferences }
      if (command === 'test_audio')
        return new Promise((_, reject) => {
          stop = () => reject({ code: 'audio_test_stopped' })
        })
      if (command === 'stop_audio_test') stop()
    })
    const unlisten = vi.fn()
    vi.mocked(listen).mockResolvedValueOnce(unlisten)
    render(<AudioSettings close={() => {}} />)
    const check = await screen.findByRole('button', { name: 'Test mic' })
    expect(listen).not.toHaveBeenCalled()
    expect(invokeBridge).not.toHaveBeenCalledWith('test_audio', expect.anything())
    fireEvent.click(check)
    expect(invokeBridge).toHaveBeenCalledWith('test_audio', { kind: 'meter', preferences })
    expect(button('Stop mic test')).toBeEnabled()
    expect(listen).toHaveBeenCalledOnce()
    const [event, send] = vi.mocked(listen).mock.calls[0]!
    const sample = (payload: number) => act(() => send({ event, id: 1, payload }))
    sample(-40)
    expect(screen.getByText('Mic test · Below threshold')).toBeVisible()
    sample(-48)
    expect(screen.getByText('Mic −48 dBFS')).toBeVisible()
    expect(screen.getByRole('meter')).toHaveAttribute('value', '-48')
    const slider = screen.getByRole('slider', { name: 'Sensitivity' })
    fireEvent.change(slider, { target: { value: 55 } })
    expect(screen.getByText('Mic test · Above threshold')).toBeVisible()
    expect(screen.queryByText('Transmitting')).toBeNull()
    expect(slider).toHaveAttribute('aria-valuetext', 'Threshold −55 dBFS')
    expect(useAudioStore.getState().preferences.threshold).toBe(-40)
    fireEvent.click(button('Stop test'))
    await screen.findByRole('button', { name: 'Test mic' })
    // Effect cleanup stops listening and resets the level after the button changes.
    await waitFor(() => expect(unlisten).toHaveBeenCalledOnce())
    await waitFor(() => expect(screen.getByRole('meter')).toHaveAttribute('value', '-96'))
    sample(-20)
    expect(screen.queryByText(/^Mic .*dBFS/)).toBeNull()
    expect(screen.getByRole('meter')).toHaveAttribute('value', '-96')
    expect(invokeBridge).not.toHaveBeenCalledWith('audio_level')
    expect(invokeBridge).not.toHaveBeenCalledWith('save_audio', expect.anything())
  })
  it('disables the slider test when the mic is unavailable', async () => {
    vi.mocked(invokeBridge).mockResolvedValueOnce({
      ...env,
      preferences: { ...env.preferences, mode: 'vad' },
      microphone: 'Denied',
    })
    render(<AudioSettings close={() => {}} />)
    expect(await screen.findByRole('button', { name: 'Test mic' })).toBeDisabled()
    expect(screen.getByRole('slider', { name: 'Sensitivity' })).toBeEnabled()
    expect(listen).not.toHaveBeenCalled()
  })
  it('stops an unfinished local mic check when the sheet closes', async () => {
    vi.mocked(invokeBridge).mockImplementation(async (command) => {
      if (command === 'audio_environment') return env
      if (command === 'test_audio') return new Promise(() => {})
    })
    const { unmount } = render(<AudioSettings close={() => {}} />)
    fireEvent.click(await screen.findByRole('button', { name: 'Test microphone' }))
    unmount()
    expect(invokeBridge).toHaveBeenCalledWith('stop_audio_test')
  })
  it('tests only the selected output when microphone access is denied, without saving the draft', async () => {
    vi.mocked(invokeBridge).mockResolvedValueOnce({ ...env, microphone: 'Denied' })
    render(<AudioSettings close={() => {}} />)
    fireEvent.change(await screen.findByLabelText('Output device'), { target: { value: 'desk' } })
    fireEvent.click(button('Play test sound'))
    await screen.findByText(/Did you hear it/)
    expect(vi.mocked(invokeBridge).mock.calls.filter(([cmd]) => cmd === 'test_audio')).toEqual([
      ['test_audio', { kind: 'output', preferences: { ...env.preferences, output: 'desk' } }],
    ])
    expect(invokeBridge).not.toHaveBeenCalledWith('save_audio', expect.anything())
    expect(useAudioStore.getState().preferences.output).toBeNull()
  })
  it('keeps both local checks unavailable and leaves mute intact during a call', async () => {
    const active = {
      serverId: 'night',
      channelId: 'green',
      ready: true,
      muted: true,
      deafened: false,
    }
    useVoiceStore.setState({ active })
    const { unmount } = render(<AudioSettings close={() => {}} />)
    await screen.findByText('Leave voice to run a local check.')
    expect(screen.queryByRole('button', { name: 'Check your headset' })).toBeNull()
    expect(button('Test microphone')).toBeDisabled()
    expect(button('Play test sound')).toBeDisabled()
    unmount()
    expect(invokeBridge).not.toHaveBeenCalledWith('test_audio', expect.anything())
    expect(invokeBridge).not.toHaveBeenCalledWith('stop_audio_test')
    expect(useVoiceStore.getState().active).toEqual(active)
  })
  it('migrates old records without enabling processing or open mic', () => {
    expect(migratePreferences({ version: 0, master: 75 })).toEqual({ ...defaults, master: 75 })
    expect(
      migratePreferences({
        mode: 'garbage',
        threshold: NaN,
        master: 999,
        jitterMin: 190,
        jitterMax: 30,
      }),
    ).toEqual(defaults)
    expect(migratePreferences(null)).toEqual(defaults)
    expect(() => migratePreferences({ version: 9 })).toThrow('newer')
    expect(migratePreferences({ version: 1, inputChannel: 3 }).inputChannel).toBe(3)
    expect(migratePreferences({ version: 1, inputChannel: 0 }).inputChannel).toBe(0)
    for (const inputChannel of [65, -1, 1.5, NaN])
      expect(migratePreferences({ version: 1, inputChannel }).inputChannel).toBe(1)
  })
  it('takes the first input by default and saves the chosen one', async () => {
    render(<AudioSettings close={() => {}} />)
    await expand()
    const select = await screen.findByLabelText('Microphone input')
    expect(select).toHaveValue('1')
    fireEvent.change(select, { target: { value: '2' } })
    fireEvent.click(button('Apply'))
    await screen.findByText('Applied and saved.')
    expect(invokeBridge).toHaveBeenCalledWith('save_audio', {
      preferences: { ...env.preferences, inputChannel: 2 },
    })
    fireEvent.change(select, { target: { value: '0' } })
    expect(select).toHaveDisplayValue('Average of all inputs')
  })
  it('offers only the inputs the device has', async () => {
    render(<AudioSettings close={() => {}} />)
    await expand()
    const select = await screen.findByLabelText('Microphone input')
    const chooseDevice = async (value: string) => {
      fireEvent.click(screen.getByRole('button', { name: 'Back to Audio' }))
      fireEvent.change(screen.getByLabelText('Microphone'), { target: { value } })
      await expand()
    }
    const offered = () =>
      Array.from((select as HTMLSelectElement).options, (option) => option.textContent)
    // The system default is the two-input USB microphone.
    expect(offered()).toEqual(['Input 1', 'Input 2', 'Average of all inputs'])
    await chooseDevice('mic')
    expect(offered()).toEqual(['Input 1', 'Input 2', 'Average of all inputs'])
    await chooseDevice('desk')
    expect(offered()).toEqual([
      ...Array.from({ length: 8 }, (_, i) => `Input ${i + 1}`),
      'Average of all inputs',
    ])
    // Nothing to average on a mono device.
    await chooseDevice('headset')
    expect(offered()).toEqual(['Input 1'])
    // A host that does not say keeps the full list.
    await chooseDevice('virtual')
    expect(offered()).toHaveLength(17)
  })
  it('shows input 1 for a saved input the device does not have, and keeps it', async () => {
    vi.mocked(invokeBridge).mockImplementation(async (command) =>
      command === 'audio_environment'
        ? { ...env, preferences: { ...env.preferences, input: 'desk', inputChannel: 5 } }
        : undefined,
    )
    render(<AudioSettings close={() => {}} />)
    await expand()
    const select = await screen.findByLabelText('Microphone input')
    expect(select).toHaveValue('5')
    fireEvent.click(screen.getByRole('button', { name: 'Back to Audio' }))
    fireEvent.change(screen.getByLabelText('Microphone'), { target: { value: 'mic' } })
    await expand()
    expect(select).toHaveValue('1')
    expect(screen.getByText(/has no Input 5; it uses Input 1/)).toBeInTheDocument()
    // Saved as chosen, so it comes back with the eight-input interface.
    fireEvent.click(button('Apply'))
    await screen.findByText('Applied and saved.')
    expect(invokeBridge).toHaveBeenCalledWith('save_audio', {
      preferences: { ...env.preferences, input: 'mic', inputChannel: 5 },
    })
  })
  it('falls back from Average on a mono device', async () => {
    vi.mocked(invokeBridge).mockImplementation(async (command) =>
      command === 'audio_environment'
        ? { ...env, preferences: { ...defaults, input: 'headset', inputChannel: 0 } }
        : undefined,
    )
    render(<AudioSettings close={() => {}} />)
    await expand()
    expect(await screen.findByLabelText('Microphone input')).toHaveValue('1')
    expect(screen.getByText(/one input; it uses Input 1/)).toBeInTheDocument()
  })
  it('offers only supported models and applies native settings', async () => {
    render(<AudioSettings close={() => {}} />)
    await screen.findByRole('option', { name: 'USB microphone' })
    fireEvent.change(screen.getByLabelText('Microphone'), { target: { value: 'mic' } })
    fireEvent.click(button('Voice activation'))
    fireEvent.click(button('Apply'))
    await screen.findByText('Applied and saved.')
    await expand()
    expect(screen.queryByRole('option', { name: /WebRTC/ })).not.toBeInTheDocument()
    expect(screen.getByLabelText(/Echo cancellation/)).toBeDisabled()
    expect(screen.queryByRole('slider', { name: 'Sensitivity' })).toBeNull()
    fireEvent.click(button('Back to Audio'))
    fireEvent.change(screen.getByRole('slider', { name: 'Sensitivity' }), { target: { value: 35 } })
    fireEvent.click(button('Apply'))
    await screen.findByText('Applied and saved.')
    expect(invokeBridge).toHaveBeenCalledWith('save_audio', {
      preferences: { ...env.preferences, input: 'mic', mode: 'vad', threshold: -35 },
    })
  })
  it('edits sensitivity only in voice activation and preserves the draft across mode changes', async () => {
    render(<AudioSettings close={() => {}} />)
    const activation = await screen.findByRole('button', { name: 'Voice activation' })
    const slider = () => screen.queryByRole('slider', { name: 'Sensitivity' })
    expect(slider()).toBeNull()
    fireEvent.click(activation)
    expect(slider()).toHaveValue('40')
    for (const [value, threshold] of [
      [0, '0'],
      [96, '−96'],
      [55, '−55'],
    ] as const) {
      fireEvent.change(slider()!, { target: { value } })
      expect(slider()).toHaveAttribute('aria-valuetext', `Threshold ${threshold} dBFS`)
      expect(screen.getByText(`Threshold ${threshold} dBFS`)).toBeVisible()
    }
    fireEvent.click(button('Push-to-talk'))
    expect(slider()).toBeNull()
    fireEvent.click(activation)
    expect(slider()).toHaveValue('55')
    fireEvent.click(button('Cancel'))
    expect(slider()).toBeNull()
    fireEvent.click(activation)
    expect(slider()).toHaveValue('40')
    expect(invokeBridge).not.toHaveBeenCalledWith('test_audio', expect.anything())
    expect(invokeBridge).not.toHaveBeenCalledWith('save_audio', expect.anything())
  })
  it('keeps the saved threshold on cancel or failed Apply and retries the same draft', async () => {
    const preferences = { ...env.preferences, mode: 'vad', threshold: -37 }
    vi.mocked(invokeBridge).mockResolvedValueOnce({ ...env, preferences })
    render(<AudioSettings close={() => {}} />)
    const slider = await screen.findByRole('slider', { name: 'Sensitivity' })
    expect(slider).toHaveValue('37')
    fireEvent.change(slider, { target: { value: 55 } })
    fireEvent.click(button('Cancel'))
    expect(slider).toHaveValue('37')
    expect(button('Apply')).toBeDisabled()
    fireEvent.change(slider, { target: { value: 55 } })
    vi.mocked(invokeBridge).mockRejectedValueOnce({ message: 'Disk full' })
    fireEvent.click(button('Apply'))
    expect(await screen.findByRole('alert')).toHaveTextContent('Still at −37 dBFS. Disk full')
    expect(slider).toHaveValue('55')
    expect(useAudioStore.getState().preferences).toEqual(preferences)
    fireEvent.click(button('Retry'))
    await screen.findByText('Applied and saved.')
    expect(useAudioStore.getState().preferences).toEqual({ ...preferences, threshold: -55 })
  })
  it('reports save failures without publishing unsaved preferences', async () => {
    render(<AudioSettings close={() => {}} />)
    await expand('Network and playback')
    vi.mocked(invokeBridge).mockRejectedValueOnce({ message: 'Device disappeared' })
    fireEvent.change(screen.getByLabelText('Master volume (%)'), { target: { value: 50 } })
    fireEvent.click(button('Apply'))
    await screen.findByRole('alert')
    expect(screen.getByRole('alert')).toHaveTextContent('Device disappeared')
    expect(useAudioStore.getState().preferences.master).toBe(100)
  })
  it('keeps the last confirmed mode on screen while the native save is pending', async () => {
    let finish!: () => void
    vi.mocked(invokeBridge).mockImplementation(async (command) => {
      if (command === 'audio_environment')
        return { ...env, microphone: 'Denied', preferences: { ...env.preferences, mode: 'vad' } }
      if (command === 'save_audio')
        return new Promise<void>((resolve) => {
          finish = resolve
        })
    })
    openSettings('audio')
    render(<SettingsWindow />)
    const mode = await screen.findByRole('button', { name: 'Push-to-talk' })
    fireEvent.click(mode)
    fireEvent.click(button('Apply'))
    fireEvent.click(screen.getByRole('button', { name: 'Close settings' }))
    expect(mode).toBeDisabled()
    expect(screen.getByText('Active now · Voice activation')).toBeVisible()
    expect(screen.getByText(/Microphone access is off/)).toBeVisible()
    expect(screen.queryByRole('dialog', { name: 'Discard the microphone change?' })).toBeNull()
    await waitFor(() => expect(finish).toBeDefined())
    finish()
    await screen.findByText('Listening · Hold Space to speak')
    expect(screen.getByText(/Microphone access is off/)).toBeVisible()
    expect(mode).toHaveFocus()
  })
  it('keeps the applied talking mode when an older device request finishes late', async () => {
    let finishLoading!: (value: typeof env) => void
    vi.mocked(invokeBridge).mockReturnValueOnce(
      new Promise((resolve) => {
        finishLoading = resolve
      }),
    )
    const earlier = environment()
    await save({ ...env.preferences, mode: 'vad' })
    finishLoading(env)
    expect((await earlier).preferences.mode).toBe('vad')
    expect(useAudioStore.getState().preferences.mode).toBe('vad')
  })
  it('Apple mode resets incompatible software stages and device selection', async () => {
    render(<AudioSettings close={() => {}} />)
    await screen.findByLabelText('Microphone')
    fireEvent.change(screen.getByLabelText('Microphone'), { target: { value: 'mic' } })
    await expand('Microphone processing')
    fireEvent.click(screen.getByLabelText('Use Apple voice processing'))
    expect(screen.getByLabelText('Microphone')).toBeDisabled()
    expect(screen.getByLabelText('Microphone')).toHaveValue('')
    expect(screen.getByLabelText('Microphone input')).toBeDisabled()
    expect(screen.getByLabelText('Noise suppression')).toBeDisabled()
  })
  it('requires confirming an old key before assigning it outside Sideband', async () => {
    useShortcuts.setState({
      snapshot: {
        ...snapshot,
        preferences: empty,
        legacyPtt: { binding: snapshot.preferences.ptt!, label: 'Space' },
      },
    })
    render(<AudioSettings close={() => {}} initialFocus="binding" />)
    const use = await screen.findByRole('button', { name: 'Use Space' })
    expect(use).toHaveFocus()
    fireEvent.click(use)
    expect(screen.getByText('Use Space outside Sideband?')).toBeVisible()
    expect(invokeBridge).not.toHaveBeenCalledWith('save_audio', expect.anything())
    fireEvent.click(button('Cancel'))
    expect(button('Use Space')).toBeEnabled()
    fireEvent.click(button('Use Space'))
    vi.mocked(invokeBridge).mockResolvedValueOnce(snapshot)
    fireEvent.click(button('Apply'))
    await screen.findByText('Listening · Hold Space to speak')
    expect(invokeBridge).toHaveBeenCalledWith('save_audio', {
      preferences: defaults,
      ptt: { binding: snapshot.preferences.ptt },
    })
    expect(useAudioStore.getState().preferences.binding).toBe('')
  })
  it('directs system-managed keys to configuration instead of capturing', async () => {
    useShortcuts.setState({
      snapshot: { ...snapshot, systemBinding: true, preferences: { ...empty, portal: true } },
    })
    render(<AudioSettings close={() => {}} />)
    fireEvent.click(await screen.findByRole('button', { name: 'Configure' }))
    expect(invokeBridge).toHaveBeenCalledWith('configure_system_shortcuts')
    expect(screen.queryByRole('button', { name: 'Set up key' })).toBeNull()
  })
  it('keeps voice activation until a global key is captured and applied', async () => {
    const unbound = { ...snapshot, preferences: empty }
    useShortcuts.setState({ snapshot: unbound })
    const mouse = { trigger: { mouse: 'Back' } }
    let captures = 0
    vi.mocked(invokeBridge).mockImplementation(async (command) => {
      if (command === 'audio_environment')
        return { ...env, preferences: { ...defaults, mode: 'vad' } }
      if (command === 'input_snapshot') return unbound
      if (command === 'capture_shortcut')
        return ++captures === 1 ? new Promise(() => {}) : { binding: mouse, label: 'Mouse 4' }
      if (command === 'save_audio')
        return { ...snapshot, preferences: { ...empty, ptt: mouse }, labels: ['Mouse 4'] }
    })
    render(<AudioSettings close={() => {}} />)
    fireEvent.click(await screen.findByRole('button', { name: 'Push-to-talk' }))
    expect(button('Apply')).toBeDisabled()
    fireEvent.click(button('Set up key'))
    expect(screen.getByText('Press a key or mouse button')).toBeVisible()
    fireEvent.keyDown(window, { key: 'Escape' })
    expect(invokeBridge).toHaveBeenCalledWith('cancel_shortcut_capture')
    fireEvent.click(button('Set up key'))
    await screen.findByText('Not listening yet · Apply to use Mouse 4')
    expect(useAudioStore.getState().preferences.mode).toBe('vad')
    fireEvent.click(button('Apply'))
    await screen.findByText('Listening · Hold Mouse 4 to speak')
    expect(invokeBridge).toHaveBeenCalledWith('save_audio', {
      preferences: defaults,
      ptt: { binding: mouse },
    })
    expect(useAudioStore.getState().preferences.mode).toBe('ptt')
  })
  it('blocks conflicts with other global shortcuts while preserving the active binding', async () => {
    const mute = { trigger: { key: 'M' } }
    const assigned = { ...snapshot, preferences: { ...snapshot.preferences, mute } }
    useShortcuts.setState({ snapshot: assigned })
    vi.mocked(invokeBridge).mockImplementation(async (command) => {
      if (command === 'audio_environment') return env
      if (command === 'input_snapshot') return assigned
      if (command === 'capture_shortcut') return { binding: mute, label: 'M' }
    })
    render(<AudioSettings close={() => {}} />)
    fireEvent.click(await screen.findByRole('button', { name: 'Change key' }))
    await screen.findByText('M is already assigned to Toggle mute.')
    expect(button('Apply')).toBeDisabled()
    fireEvent.click(button('Cancel'))
    expect(screen.getByText('Listening · Hold Space to speak')).toBeVisible()
  })
  it('routes unavailable input access to the system and does not offer in-app capture', async () => {
    useShortcuts.setState({
      snapshot: { ...snapshot, permission: 'Input Monitoring', running: false },
    })
    render(<AudioSettings close={() => {}} />)
    await screen.findByText('Mic off · Input permission needed')
    expect(screen.getByText(/Allow Input Monitoring/)).toBeVisible()
    fireEvent.click(button('Open settings'))
    expect(invokeBridge).toHaveBeenCalledWith('configure_system_shortcuts')
    expect(invokeBridge).not.toHaveBeenCalledWith('capture_shortcut')
  })
  it('preserves both applied preferences and key if a combined edit fails, then retries', async () => {
    const binding = { trigger: { key: 'KeyV' } }
    let attempts = 0
    vi.mocked(invokeBridge).mockImplementation(async (command) => {
      if (command === 'audio_environment') return env
      if (command === 'input_snapshot') return snapshot
      if (command === 'capture_shortcut') return { binding, label: 'V' }
      if (command === 'save_audio') {
        if (++attempts === 1) throw new Error('Device unavailable')
        return { ...snapshot, preferences: { ...empty, ptt: binding }, labels: ['V'] }
      }
    })
    render(<AudioSettings close={() => {}} />)
    fireEvent.click(await screen.findByRole('button', { name: 'Change key' }))
    await screen.findByText('Not listening yet · Apply to use V')
    fireEvent.change(screen.getByLabelText('Release delay'), { target: { value: '280' } })
    fireEvent.click(button('Apply'))
    await screen.findByText(/Previous settings still active/)
    expect(useShortcuts.getState().snapshot?.preferences.ptt).toEqual(snapshot.preferences.ptt)
    expect(useAudioStore.getState().preferences.releaseMs).toBe(150)
    expect(button('Retry')).toHaveFocus()
    fireEvent.click(button('Retry'))
    await screen.findByText('Listening · Hold V to speak')
    expect(useAudioStore.getState().preferences.releaseMs).toBe(280)
  })
  it('shows push-to-talk as paused while macOS withholds keys, and listening afterwards', async () => {
    render(<AudioSettings close={() => {}} />)
    await screen.findByText('Listening · Hold Space to speak')
    act(() => useShortcuts.setState({ snapshot: { ...snapshot, suspended: true } }))
    expect(screen.getByText('Mic off · Shortcuts paused')).toBeVisible()
    expect(screen.getByText('Listening resumes after you leave the password field.')).toBeVisible()
    expect(screen.queryByText(/^Listening ·/)).toBeNull()
    act(() => useShortcuts.setState({ snapshot }))
    expect(screen.getByText('Listening · Hold Space to speak')).toBeVisible()
  })
  it('ignores a capture result that arrives after cancellation', async () => {
    let finish!: (capture: unknown) => void
    render(<AudioSettings close={() => {}} />)
    const change = await screen.findByRole('button', { name: 'Change key' })
    vi.mocked(invokeBridge).mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = resolve
        }),
    )
    fireEvent.click(change)
    fireEvent.click(button('Cancel capture'))
    finish({ binding: { trigger: { key: 'KeyV' } }, label: 'V' })
    await Promise.resolve()
    expect(button('Apply')).toBeDisabled()
    expect(screen.getByText('Listening · Hold Space to speak')).toBeVisible()
  })
  it('validates release delay, previews edits locally and restores on Cancel', async () => {
    render(<AudioSettings close={() => {}} />)
    const delay = await screen.findByRole('spinbutton', { name: 'Release delay' })
    expect(delay).toHaveValue(150)
    for (const value of ['', '-10', '1001', '2010']) {
      fireEvent.change(delay, { target: { value } })
      expect(button('Apply')).toBeDisabled()
      expect(screen.getByRole('alert')).toHaveTextContent('Use 0–2,000 ms')
    }
    for (const value of ['0', '2000', '350']) {
      fireEvent.change(delay, { target: { value } })
      expect(button('Apply')).toBeEnabled()
      expect(useAudioStore.getState().preferences.releaseMs).toBe(150)
    }
    fireEvent.click(button('Cancel'))
    expect(delay).toHaveValue(150)
    fireEvent.change(delay, { target: { value: '350' } })
    fireEvent.click(button('Apply'))
    await screen.findByText('Applied and saved.')
    expect(useAudioStore.getState().preferences.releaseMs).toBe(350)
  })
  it('acknowledges the one-time migration without resetting the device or applying a draft', async () => {
    vi.mocked(invokeBridge).mockResolvedValueOnce({
      ...env,
      openMicrophoneRemoved: true,
      preferences: { ...env.preferences, mode: 'vad', input: 'mic' },
    })
    render(<AudioSettings close={() => {}} />)
    expect(await screen.findByText('Voice activation has replaced Open microphone.')).toBeVisible()
    fireEvent.click(screen.getByRole('button', { name: 'Got it' }))
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Got it' })).toBeNull())
    expect(invokeBridge).toHaveBeenCalledWith('acknowledge_voice_activation')
    expect(invokeBridge).not.toHaveBeenCalledWith('save_audio', expect.anything())
    expect(screen.getByLabelText('Microphone')).toHaveValue('mic')
  })
  it('calibration uses local samples and changes the draft until Apply', async () => {
    render(<AudioSettings close={() => {}} />)
    await screen.findByLabelText('Talking mode')
    fireEvent.click(button('Voice activation'))
    fireEvent.click(button('Apply'))
    await screen.findByText('Applied and saved.')
    await expand()
    vi.mocked(invokeBridge).mockResolvedValueOnce(-28)
    fireEvent.click(screen.getByRole('button', { name: /Auto-calibrate/ }))
    await waitFor(() => expect(button('Back to Audio')).toBeEnabled())
    fireEvent.click(button('Back to Audio'))
    expect(screen.getByRole('slider', { name: 'Sensitivity' })).toHaveValue('28')
    expect(useAudioStore.getState().preferences.threshold).toBe(-40)
  })
})
