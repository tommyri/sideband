import { SharingShortcut } from '../audio/SharingShortcut'
import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { useSettings } from '../navigation'
import { ShortcutSettings } from './ShortcutSettings'
import { ShortcutGuard } from './ShortcutGuard'
import { conflicts, empty, useShortcuts, type Snapshot } from './store'
import { invokeBridge } from '../../../lib/tauri'
vi.mock('../../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
const snapshot: Snapshot = {
  preferences: empty,
  labels: ['Not bound', 'Not bound', 'Not bound'],
  running: false,
  capturing: false,
  suspended: false,
  mouse: true,
  captureSupported: true,
  systemBinding: false,
  permission: 'Input Monitoring',
  limitations: [],
  linux: false,
  error: '',
  events: [],
}
beforeEach(() => {
  useShortcuts.setState({ snapshot: null })
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'input_snapshot' ? snapshot : undefined,
  )
})
afterEach(() => {
  cleanup()
  vi.clearAllMocks()
})
it('opening settings only reads capabilities and never starts or captures input', async () => {
  render(<ShortcutSettings close={() => {}} />)
  await screen.findByText('Set up once in Audio.')
  await waitFor(() => expect(screen.getByText('Open Audio')).toBeEnabled())
  fireEvent.click(screen.getByText('Open Audio'))
  expect(useSettings.getState().route).toEqual({ section: 'audio', audioFocus: 'binding' })
  expect(screen.queryByText('Capture push-to-talk')).toBeNull()
  expect(invokeBridge).toHaveBeenCalledWith('input_snapshot')
  expect(invokeBridge).not.toHaveBeenCalledWith('capture_shortcut')
  expect(invokeBridge).not.toHaveBeenCalledWith('save_shortcuts', expect.anything())
})
it('captures a native binding into a draft and saves only on explicit action', async () => {
  render(<ShortcutSettings close={() => {}} />)
  const capture = await screen.findByRole('button', { name: 'Set shortcut for toggle mute' })
  const binding = { trigger: { key: 'KeyM' } }
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'capture_shortcut'
      ? { binding, label: 'M' }
      : command === 'save_shortcuts'
        ? { ...snapshot, preferences: { ...empty, mute: binding }, running: true }
        : snapshot,
  )
  fireEvent.click(capture)
  await screen.findByText('M')
  expect(invokeBridge).not.toHaveBeenCalledWith('save_shortcuts', expect.anything())
  fireEvent.click(screen.getByRole('button', { name: 'Apply' }))
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenCalledWith('save_shortcuts', {
      preferences: { ...empty, mute: binding },
    }),
  )
})
it('blocks overlapping triggers even when modifiers differ', () => {
  expect(
    conflicts({
      ...empty,
      ptt: { trigger: { key: 'KeyV' } },
      mute: { trigger: { key: 'KeyV' }, modifiers: { ctrl: true } },
    }),
  ).toBe(true)
  expect(conflicts(empty)).toBe(false)
})
it('accepts one shortcut for mute and deafen, and says what it does', async () => {
  const key = { trigger: { key: 'KeyM' } }
  // The app fills in the modifiers that a new shortcut leaves out.
  const none = { ctrl: false, shift: false, alt: false, meta: false }
  const shared = { ...empty, mute: key, deafen: { ...key, modifiers: none } }
  expect(conflicts(shared)).toBe(false)
  expect(conflicts({ ...shared, ptt: key })).toBe(true)
  expect(conflicts({ ...shared, sharing: key })).toBe(true)
  expect(conflicts({ ...shared, mute: { ...key, modifiers: { ctrl: true } } })).toBe(true)

  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'capture_shortcut'
      ? { binding: key, label: 'M' }
      : {
          ...snapshot,
          preferences: { ...empty, deafen: key },
          labels: ['Not bound', 'Not bound', 'M'],
        },
  )
  render(<ShortcutSettings close={() => {}} />)
  await screen.findByText('Also turns off your microphone.')
  expect(screen.queryByText(/Same shortcut as deafen/)).toBeNull()
  fireEvent.click(await screen.findByRole('button', { name: 'Set shortcut for toggle mute' }))
  expect(await screen.findByText(/Same shortcut as deafen/)).toBeVisible()
  expect(screen.queryByRole('alert')).toBeNull()
  await waitFor(() => expect(screen.getByRole('button', { name: 'Apply' })).toBeEnabled())
})
it('says beside the shortcut what else uses it, and keeps the keyboard focus there', async () => {
  const space = { trigger: { key: 'Space' } }
  let finish: (choice: unknown) => void = () => {}
  let fail: (error: unknown) => void = () => {}
  vi.mocked(invokeBridge).mockImplementation((command) =>
    command === 'capture_shortcut'
      ? new Promise((resolve, reject) => {
          finish = resolve
          fail = reject
        })
      : Promise.resolve({
          ...snapshot,
          preferences: { ...empty, ptt: space, mute: { trigger: { key: 'KeyM' } } },
          labels: ['Space', 'M', 'Not bound'],
        }),
  )
  render(<ShortcutSettings close={() => {}} />)
  const change = () => screen.findByRole('button', { name: 'Change shortcut for toggle mute' })
  await waitFor(async () => expect(await change()).toBeEnabled())
  fireEvent.click(await change())
  const prompt = await screen.findByText(/^Press and release a key/)
  expect(prompt).toHaveFocus()
  await act(async () => finish({ binding: space, label: 'Space' }))
  const alert = await screen.findByRole('alert')
  expect(alert).toHaveTextContent('Space is already used for push-to-talk.')
  expect(await change()).toHaveFocus()
  expect(await change()).toHaveAccessibleDescription(/already used for push-to-talk/)
  expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled()

  // The person's own cancel isn't an error. A capture that times out is.
  fireEvent.click(await change())
  fireEvent.click(await screen.findByRole('button', { name: 'Cancel setting toggle mute' }))
  await act(async () => fail({ message: 'Capture cancelled' }))
  expect(await change()).toHaveFocus()
  expect(screen.queryByText('Capture cancelled')).toBeNull()
  fireEvent.click(await change())
  await act(async () => fail({ message: 'Capture timed out' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('Capture timed out')

  fireEvent.click(screen.getByRole('button', { name: 'Clear toggle mute' }))
  expect(screen.queryByRole('alert')).toBeNull()
  expect(screen.getByRole('button', { name: 'Set shortcut for toggle mute' })).toHaveFocus()
})
it('shows system-managed options rather than raw capture for a portal', async () => {
  vi.mocked(invokeBridge).mockResolvedValue({
    ...snapshot,
    systemBinding: true,
    captureSupported: false,
    mouse: false,
    linux: true,
  })
  render(<ShortcutSettings close={() => {}} />)
  await screen.findByLabelText('Enable system-managed PTT, mute and deafen')
  expect(screen.queryByRole('button', { name: 'Capture push-to-talk' })).not.toBeInTheDocument()
})
it('disables capture on an unavailable backend', async () => {
  vi.mocked(invokeBridge).mockResolvedValue({ ...snapshot, captureSupported: false, mouse: false })
  render(<ShortcutSettings close={() => {}} />)
  expect(await screen.findByRole('button', { name: 'Set shortcut for toggle mute' })).toBeDisabled()
})
it('suspends for password focus and in-app binding capture, then resumes', async () => {
  render(
    <>
      <ShortcutGuard />
      <input type="password" aria-label="Password" />
      <button>Elsewhere</button>
      <div data-testid="capture" />
    </>,
  )
  await act(async () => screen.getByLabelText('Password').focus())
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenCalledWith(
      'suspend_shortcuts',
      expect.objectContaining({ suspended: true }),
    ),
  )
  vi.mocked(invokeBridge).mockClear()
  await act(async () => screen.getByRole('button', { name: 'Elsewhere' }).focus())
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenCalledWith(
      'suspend_shortcuts',
      expect.objectContaining({ suspended: false }),
    ),
  )
  vi.mocked(invokeBridge).mockClear()
  await act(async () => screen.getByTestId('capture').setAttribute('data-binding-capture', 'true'))
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenCalledWith(
      'suspend_shortcuts',
      expect.objectContaining({ suspended: true }),
    ),
  )
})

it('checks the pending push-to-talk key, global actions and reserved keys before saving sharing', async () => {
  const prefs = { ...empty, mute: { trigger: { key: 'KeyV' } } }
  useShortcuts.setState({ snapshot: { ...snapshot, preferences: prefs } })
  render(<SharingShortcut ptt={{ trigger: { key: 'Space' } }} />)
  fireEvent.click(screen.getByText('Set shortcut'))
  fireEvent.keyDown(window, { code: 'Space', key: ' ' })
  expect(screen.getByRole('alert')).toHaveTextContent('push-to-talk')
  fireEvent.keyDown(window, { code: 'KeyV', key: 'v' })
  expect(screen.getByRole('alert')).toHaveTextContent('mute')
  fireEvent.keyDown(window, { code: 'KeyD', key: 'd', ctrlKey: true, shiftKey: true })
  expect(screen.getByRole('alert')).toHaveTextContent('Diagnostics')
  fireEvent.keyDown(window, { code: 'Escape', key: 'Escape' })
  expect(screen.getByText('Not set')).toBeVisible()
  fireEvent.click(screen.getByText('Set shortcut'))
  fireEvent.keyDown(window, { code: 'Digit9', key: '9', ctrlKey: true, shiftKey: true })
  expect(screen.getByText('Ctrl + Shift + 9')).toBeVisible()
  expect(invokeBridge).not.toHaveBeenCalled()
  vi.mocked(invokeBridge).mockResolvedValueOnce({
    ...snapshot,
    preferences: {
      ...prefs,
      sharing: { trigger: { key: 'Digit9' }, modifiers: { ctrl: true, shift: true } },
    },
  })
  fireEvent.click(screen.getByText('Save shortcut'))
  await screen.findByText('Change shortcut')
  expect(invokeBridge).toHaveBeenCalledWith('save_shortcuts', {
    preferences: expect.objectContaining({
      mute: prefs.mute,
      sharing: expect.objectContaining({ trigger: { key: 'Digit9' } }),
    }),
  })
  await waitFor(() => expect(screen.getByText('Clear')).toBeEnabled())
  fireEvent.click(screen.getByText('Clear'))
  expect(screen.getByText('Save shortcut')).toBeVisible()
  expect(invokeBridge).toHaveBeenCalledTimes(1)
})

it('never says that shortcuts listen while macOS withholds keys', async () => {
  const paused = {
    ...snapshot,
    preferences: { ...empty, ptt: { trigger: { key: 'KeyV' } } },
    labels: ['V', 'Not bound', 'Not bound'],
    running: true,
    suspended: true,
  }
  vi.mocked(invokeBridge).mockResolvedValue(paused)
  render(<ShortcutSettings close={() => {}} />)
  await screen.findByText('V · Paused')
  expect(screen.getByText('Suspended for private input')).toBeVisible()
  fireEvent.click(screen.getByRole('button', { name: 'Retry saved bindings' }))
  expect(await screen.findByText(/Listening is suspended/)).toBeVisible()
  expect(screen.queryByText('Listening')).toBeNull()
  act(() => useShortcuts.setState({ snapshot: { ...paused, suspended: false } }))
  expect(screen.getByText('Listening')).toBeVisible()
  expect(screen.getByText(/Global shortcuts are listening/)).toBeVisible()
})
