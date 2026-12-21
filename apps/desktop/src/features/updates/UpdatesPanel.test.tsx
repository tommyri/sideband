import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { CHECK_INTERVAL, SettingsButton } from '../settings/SettingsButton'
import { checkForUpdate, useUpdates } from './store'
import { useVoiceStore } from '../voice/store'
import { SettingsWindow } from '../settings/SettingsWindow'
import { closeSettings, openSettings } from '../settings/navigation'
import { invokeBridge } from '../../lib/tauri'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../notifications/NotificationSettings', () => ({ NotificationSettings: () => null }))
function openUpdates() {
  fireEvent.click(screen.getByRole('button', { name: 'Settings' }))
  expect(screen.getByRole('button', { name: 'Notifications' })).toHaveAttribute(
    'aria-current',
    'page',
  )
  fireEvent.click(screen.getByRole('button', { name: 'Updates and build' }))
}
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
})
afterEach(() => {
  cleanup()
  closeSettings()
  useVoiceStore.setState({ active: null })
  useUpdates.setState({ channel: null, status: null, error: '', busy: null })
  vi.clearAllMocks()
  vi.unstubAllGlobals()
  vi.useRealTimers()
})
it('checks on startup and every six hours without installing automatically; cleans up timer', async () => {
  vi.useFakeTimers()
  vi.mocked(invokeBridge).mockResolvedValue({ enabled: true, version: '0.0.2', notes: 'Changes' })
  const view = render(<SettingsButton />)
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0)
  })
  expect(invokeBridge).toHaveBeenCalledTimes(1)
  await act(async () => {
    await vi.advanceTimersByTimeAsync(CHECK_INTERVAL)
  })
  expect(invokeBridge).toHaveBeenCalledTimes(2)
  expect(invokeBridge).not.toHaveBeenCalledWith('install_update')
  view.unmount()
  await vi.advanceTimersByTimeAsync(CHECK_INTERVAL)
  expect(invokeBridge).toHaveBeenCalledTimes(2)
})
it.each(['0.1.4-alpha.4', '1.2.3'])(
  'browses local notes without checking for updates and marks only the installed version %s',
  async (version) => {
    vi.mocked(invokeBridge).mockImplementation(async (command) => {
      if (command === 'get_update_channel') return 'testing'
      if (command === 'test_build_identity')
        return { version, target: 'aarch64-apple-darwin', channel: 'alpha', commit: 'da1613f' }
      return null
    })
    openSettings('updates')
    render(<SettingsWindow />)
    await screen.findByText('da1613f')
    const history = screen.getByText('Release history')
    const title = screen.getByText('Read room chat before joining voice')
    expect(title).not.toBeVisible()
    fireEvent.click(history)
    expect(title).toBeVisible()
    if (version === '0.1.4-alpha.4')
      expect(title.closest('summary')).toContainElement(screen.getByText('Installed'))
    else expect(screen.queryByText('Installed')).toBeNull()
    fireEvent.click(title)
    expect(screen.getByText(/Click a voice room once/)).toBeVisible()
    fireEvent.click(title)
    expect(screen.getByText(/Click a voice room once/)).not.toBeVisible()
    expect(screen.getByRole('radio', { name: 'Stable' })).toBeChecked()
    expect(invokeBridge).not.toHaveBeenCalledWith('check_update')
  },
)

it('renders release notes as text and requires explicit install; failures allow retry', async () => {
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'install_update') throw new Error('Signature verification failed')
    if (command === 'get_update_channel') return 'testing'
    if (command === 'test_build_identity') return null
    return { enabled: true, version: '0.0.2', notes: '<script>untrusted()</script>' }
  })
  render(
    <>
      <SettingsButton />
      <SettingsWindow />
    </>,
  )
  await waitFor(() =>
    expect(screen.getByRole('button', { name: 'Settings' })).toHaveAttribute(
      'aria-description',
      'Update available: 0.0.2',
    ),
  )
  openUpdates()
  expect(screen.getByRole('button', { name: 'Updates and build' })).toHaveAttribute(
    'aria-description',
    'Update available: 0.0.2',
  )
  fireEvent.click(screen.getByText('Release notes'))
  expect(screen.getByText('<script>untrusted()</script>')).toBeVisible()
  expect(document.querySelector('script')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Install and restart' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('Signature verification failed')
  await waitFor(() =>
    expect(screen.getByRole('button', { name: 'Retry installation' })).toBeEnabled(),
  )
  expect(invokeBridge).toHaveBeenCalledWith('install_update', { version: '0.0.2', leave: null })
})

it('keeps the call through verification, retry and a background check, then confirms the current room', async () => {
  const active = { serverId: 'night', channelId: 'one', ready: true, muted: false, deafened: false }
  const status = { enabled: true, version: '0.1.4-alpha.5', notes: null }
  useVoiceStore.setState({ active })
  useUpdates.setState({ channel: 'alpha', status })
  let attempts = 0
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'download_update' && !attempts++)
      throw new Error('Signature verification failed')
    return null
  })
  openSettings('updates')
  render(<SettingsWindow />)
  const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
  click('Download update')
  expect(await screen.findByRole('alert')).toHaveTextContent('Signature verification failed')
  expect(useVoiceStore.getState().active).toEqual(active)
  click('Try again')
  await screen.findByRole('button', { name: 'Leave voice and restart' })
  await checkForUpdate()
  expect(invokeBridge).not.toHaveBeenCalledWith('check_update')
  expect(
    vi
      .mocked(invokeBridge)
      .mock.calls.some(([command]) => ['leave_voice', 'install_update'].includes(command)),
  ).toBe(false)
  act(() => useVoiceStore.setState({ active: { ...active, channelId: 'two' } }))
  click('Leave voice and restart')
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenCalledWith('install_update', {
      version: status.version,
      leave: { serverId: 'night', channelId: 'two' },
    }),
  )
  expect(attempts).toBe(2)
})

it('uses the verified download if voice ends before installation', async () => {
  useUpdates.setState({
    channel: 'alpha',
    status: { enabled: true, version: '1.0.0', ready: true, notes: null },
  })
  vi.mocked(invokeBridge).mockResolvedValue(null)
  openSettings('updates')
  render(<SettingsWindow />)
  fireEvent.click(screen.getByRole('button', { name: 'Install and restart' }))
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenCalledWith('install_update', { version: '1.0.0', leave: null }),
  )
  expect(
    vi.mocked(invokeBridge).mock.calls.some(([command]) => command === 'download_update'),
  ).toBe(false)
})
it('explains manual updates when signing configuration or package support is absent', async () => {
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'get_update_channel') return 'testing'
    if (command === 'test_build_identity') return null
    return { enabled: false, version: null, notes: null }
  })
  render(
    <>
      <SettingsButton />
      <SettingsWindow />
    </>,
  )
  openUpdates()
  expect(await screen.findByText(/This build uses manual updates/)).toBeInTheDocument()
  expect(screen.queryByRole('button', { name: 'Install and restart' })).toBeNull()
})
it('reports offline failures and recovers on manual retry', async () => {
  let attempts = 0
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'get_update_channel') return 'testing'
    if (command === 'test_build_identity') return null
    if (++attempts === 1) throw new Error('Offline')
    return { enabled: true, version: null, notes: null }
  })
  render(
    <>
      <SettingsButton />
      <SettingsWindow />
    </>,
  )
  openUpdates()
  expect(await screen.findByRole('alert')).toHaveTextContent('Offline')
  fireEvent.click(screen.getByRole('button', { name: 'Check for updates' }))
  expect(await screen.findByText('You’re up to date.')).toBeInTheDocument()
  expect(screen.queryByRole('alert')).toBeNull()
})

it('switches signed feeds, drops the old offer and displays the original build identity', async () => {
  let channel = 'testing'
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    if (command === 'get_update_channel') return channel
    if (command === 'set_update_channel') {
      channel = String(args?.channel)
      return
    }
    if (command === 'test_build_identity')
      return {
        version: '0.1.3',
        channel: 'test',
        commit: 'f1d52de',
        target: 'x86_64-pc-windows-msvc',
        dirty: false,
        origin: 'github',
        profile: 'release',
      }
    return { enabled: true, version: channel === 'alpha' ? '0.1.4-alpha.1' : null, notes: null }
  })
  render(
    <>
      <SettingsButton />
      <SettingsWindow />
    </>,
  )
  openUpdates()
  expect(await screen.findByText('f1d52de')).toBeVisible()
  await screen.findByText('You’re up to date.')
  fireEvent.click(screen.getByRole('radio', { name: 'Alpha' }))
  expect(await screen.findByText('Sideband 0.1.4-alpha.1 is available.')).toBeVisible()
  expect(screen.getByText('Windows · x86_64')).toBeVisible()
  expect(screen.getByRole('radio', { name: 'Alpha' })).toBeChecked()
  expect(screen.getByText('Testing', { selector: 'dd' })).toBeVisible()
  expect(invokeBridge).toHaveBeenCalledWith('set_update_channel', { channel: 'alpha' })
  fireEvent.click(screen.getByRole('radio', { name: 'Stable' }))
  await screen.findByText('You’re up to date.')
  expect(screen.queryByRole('button', { name: 'Install and restart' })).toBeNull()
  expect(invokeBridge).not.toHaveBeenCalledWith('install_update')
})

it.each(['offer', 'error'])(
  'ignores a late %s after switching away from a slow feed',
  async (result) => {
    let channel = 'alpha'
    let finish!: () => void
    vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
      if (command === 'get_update_channel') return channel
      if (command === 'set_update_channel') {
        channel = String(args?.channel)
        return
      }
      if (command !== 'check_update') return null
      if (channel === 'alpha') {
        await new Promise<void>((resolve) => {
          finish = resolve
        })
        if (result === 'error') throw new Error('Old feed timed out')
        return { enabled: true, version: '0.1.4-alpha.2', notes: 'Old offer' }
      }
      return { enabled: true, version: null, notes: null }
    })
    render(
      <>
        <SettingsButton />
        <SettingsWindow />
      </>,
    )
    openUpdates()
    await screen.findByText('Checking for updates…')
    const stable = screen.getByRole('radio', { name: 'Stable' })
    await waitFor(() => expect(stable).toBeEnabled())
    fireEvent.click(stable)
    await screen.findByText('You’re up to date.')
    await act(async () => {
      finish()
    })
    expect(stable).toBeChecked()
    expect(screen.getByText('You’re up to date.')).toBeVisible()
    expect(screen.queryByRole('alert')).toBeNull()
    expect(screen.queryByRole('button', { name: 'Install and restart' })).toBeNull()
    expect(invokeBridge).not.toHaveBeenCalledWith('install_update')
  },
)

it('keeps the saved selection when writing fails and lets the user retry', async () => {
  let saves = 0
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'get_update_channel') return 'alpha'
    if (command === 'set_update_channel' && ++saves === 1) throw new Error('Cannot save preference')
    if (command === 'check_update') return { enabled: false, version: null, notes: null }
    return null
  })
  openSettings('updates')
  render(<SettingsWindow />)
  const alpha = screen.getByRole('radio', { name: 'Alpha' })
  const stable = screen.getByRole('radio', { name: 'Stable' })
  await waitFor(() => expect(alpha).toBeChecked())
  fireEvent.click(stable)
  expect(await screen.findByRole('alert')).toHaveTextContent('Cannot save preference')
  expect(alpha).toBeChecked()
  fireEvent.click(stable)
  await screen.findByText(/This build uses manual updates/)
  expect(stable).toBeChecked()
  expect(screen.queryByRole('button', { name: 'Install and restart' })).toBeNull()
})

it.each([
  ['aarch64-apple-darwin', 'macOS · aarch64'],
  ['x86_64-pc-windows-msvc', 'Windows · x86_64'],
])(
  'copies only build information and keeps the full revision readable on %s',
  async (target, platform) => {
    const commit = 'eb4167e284555989335b8eef78c408e0e98aa9b3'
    const writeText = vi.fn().mockResolvedValue(undefined)
    vi.stubGlobal('navigator', Object.create(navigator, { clipboard: { value: { writeText } } }))
    vi.mocked(invokeBridge).mockImplementation(async (command) => {
      if (command === 'get_update_channel') return 'testing'
      if (command === 'test_build_identity')
        return {
          version: '0.1.4-alpha.1',
          channel: 'alpha',
          target,
          commit,
          dirty: false,
          origin: 'github-actions',
          profile: 'release',
          artifacts: [{ file: '/private/build/Sideband' }],
        }
    })
    openSettings('updates')
    render(<SettingsWindow />)
    expect(await screen.findByText(platform)).toBeVisible()
    expect(screen.getByText(commit.slice(0, 7))).toBeVisible()
    expect(screen.getByText('GitHub Actions')).toBeVisible()
    expect(screen.getByRole('radio', { name: 'Stable' })).toBeChecked()
    const copy = screen.getByRole('button', { name: 'Copy build info' })
    fireEvent.click(copy)
    expect(await screen.findByText('Build info copied.')).toBeVisible()
    const expectedReport = [
      'Version: 0.1.4-alpha.1',
      `Platform: ${target}`,
      'Build channel: Alpha',
      `Revision: ${commit}`,
      'Origin: github-actions',
      'Build profile: release',
      'Update channel: Stable',
    ].join('\n')
    expect(writeText).toHaveBeenCalledWith(expectedReport)
    writeText.mockRejectedValueOnce(new Error('Clipboard unavailable'))
    fireEvent.click(copy)
    const report = await screen.findByRole('textbox', { name: 'Full build report' })
    expect(report).toHaveFocus()
    expect(report).toHaveAttribute('readonly')
    expect(report).toHaveValue(expectedReport)
    expect(screen.getByText(commit.slice(0, 7))).toBeVisible()
  },
)
