import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { SourcePicker } from './SourcePicker'
import { StreamControls, WatchStream } from './StreamControls'
import { isBroadcasting, startSharing, useStreams } from './store'
import { useVoiceStore } from '../voice/store'
import * as api from './api'
vi.mock('./api', async (importOriginal) => ({
  ...(await importOriginal<typeof api>()),
  sources: vi.fn(),
  preview: vi.fn(),
  start: vi.fn(),
  playback: vi.fn(),
  change: vi.fn(),
  stop: vi.fn(),
  stopSound: vi.fn(),
  privacy: vi.fn(),
  cancelChange: vi.fn(),
  watch: vi.fn(),
}))
const share = { track: 7, user: 'friend', channel: 'room' }
const voice = { serverId: 'server', channelId: 'room', muted: false, deafened: false, ready: true }
const quality: api.Advice = {
  probes: [],
  available: ['720p30', '1080p30', '1080p60', '1440p30', '1440p60'],
  recommended: '1080p30',
  uploadBps: null,
}
const viewer: api.Watching = {
  tileLimited: false,
  receivingLow: false,
  quality: 'auto',
  full: null,
  low: null,
  received: null,
  sound: null,
  label: 'viewer',
  track: 7,
  popped: false,
  pictureReady: true,
  state: 'playing',
}
const member = <WatchStream server="server" share={share} name="Mina" />
beforeEach(() => {
  vi.clearAllMocks()
  localStorage.clear()
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '')
  }
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open')
  }
  vi.mocked(api.sources).mockResolvedValue([
    {
      quality,
      sound: false,
      id: 'portal',
      label: 'System picker',
      kind: 'portal',
      detail: '',
      icon: null,
    },
  ])
  vi.mocked(api.preview).mockResolvedValue('data:image/png;base64,iVBORw0KGgo=')
  vi.mocked(api.start).mockResolvedValue()
  useStreams.setState({
    broadcasting: false,
    views: {
      server: {
        canShare: true,
        tracks: [share],
        share: null,
        watching: [],
      },
    },
  })
  useVoiceStore.setState({ active: voice, views: {} })
})
afterEach(cleanup)
it('requires an explicit source and sends quality/cursor choices', async () => {
  const close = vi.fn()
  render(<SourcePicker server="server" channel="room" allowed close={close} />)
  const start = screen.getByRole('button', { name: 'Share' })
  expect(start).toBeDisabled()
  fireEvent.click(await screen.findByLabelText(/System picker/))
  fireEvent.click(screen.getByLabelText('Quality'))
  fireEvent.click(screen.getByRole('menuitemradio', { name: /720p/ }))
  fireEvent.click(screen.getByLabelText('Show cursor'))
  fireEvent.click(start)
  await waitFor(() =>
    expect(api.start).toHaveBeenCalledWith('server', 'room', 'portal', '720p30', false, false),
  )
  expect(close).toHaveBeenCalledOnce()
  expect(api.preview).not.toHaveBeenCalled()
})
it('blocks sharing after permission loss while the picker is open', async () => {
  const props = { server: 'server', channel: 'room', close: vi.fn() }
  const { rerender } = render(<SourcePicker {...props} allowed />)
  fireEvent.click(await screen.findByLabelText(/System picker/))
  rerender(<SourcePicker {...props} allowed={false} />)
  expect(screen.getByRole('button', { name: 'Share' })).toBeDisabled()
  expect(screen.getByRole('alert')).toHaveTextContent('STREAM permission')
  expect(api.start).not.toHaveBeenCalled()
})
it('surfaces capture permission errors and permits retry', async () => {
  vi.mocked(api.sources).mockRejectedValueOnce({ message: 'Screen Recording access denied' })
  render(<SourcePicker server="server" channel="room" allowed close={vi.fn()} />)
  expect(await screen.findByRole('alert')).toHaveTextContent('Screen Recording access denied')
  fireEvent.click(screen.getByRole('button', { name: 'Refresh' }))
  expect(await screen.findByLabelText(/System picker/)).toBeVisible()
})
function publish(patch: Partial<api.Share> = {}) {
  useStreams.setState({
    views: {
      server: {
        canShare: true,
        tracks: [],
        watching: [],
        share: {
          server: 'server',
          channel: 'room',
          id: 'current',
          sound: 'on',
          display: true,
          source: 'Display',
          state: 'sharing',
          viewers: 2,
          quality,
          preset: '1080p30',
          cursor: true,
          fps: 30,
          bitrate: 3800000,
          limit: null,
          renditions: '1 on low rendition · 4.0 Mb/s',
          error: null,
          ...patch,
        },
      },
    },
  })
}
it('keeps live details and focus as viewers arrive and leave', () => {
  publish({ viewers: 0, fps: 0, bitrate: 0 })
  render(<StreamControls server="server" channel="room" connected />)
  fireEvent.click(screen.getByRole('button', { name: 'Share details for Display' }))
  const panel = within(screen.getByRole('dialog'))
  expect(panel.getByRole('status')).toHaveTextContent('LIVE · 0 watching')
  expect(panel.getByText('Idle')).toBeVisible()
  const change = panel.getByRole('button', { name: 'Change source' })
  change.focus()

  act(() => publish({ viewers: 1, fps: 0, bitrate: 0 }))
  expect(panel.getByText('Measuring…')).toBeVisible()
  act(() => publish())
  expect(panel.getByText('30 FPS · 3.8 Mb/s')).toBeVisible()
  act(() => publish({ viewers: 1 }))
  expect(panel.getByText('30 FPS · 3.8 Mb/s')).toBeVisible()

  // A stale sample must not linger after the last viewer leaves.
  act(() => publish({ viewers: 0 }))
  expect(panel.getByText('Idle')).toBeVisible()
  expect(panel.queryByText(/Mb\/s/)).toBeNull()
  expect(change).toHaveFocus()
  expect(panel.getByRole('button', { name: 'Stop sharing' })).toBeEnabled()
})
it('gates Share screen and exposes aggregate viewer count and Stop', () => {
  useStreams.setState({
    views: { server: { canShare: false, tracks: [], share: null, watching: [] } },
  })
  const { unmount } = render(<StreamControls server="server" channel="room" connected />)
  expect(screen.getByRole('button', { name: 'Share screen' })).toBeDisabled()
  unmount()
  publish()
  render(<StreamControls server="server" channel="room" connected />)
  expect(screen.queryByText('2 watching')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Share details for Display' }))
  expect(screen.getByRole('status')).toHaveTextContent('2 watching')
  expect(screen.getByText('30 FPS · 3.8 Mb/s')).toBeInTheDocument()
  vi.mocked(api.stop).mockResolvedValue()
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Stop sharing' }))
  expect(api.stop).toHaveBeenCalledOnce()
})
it.each([
  ['denied', false, 'Studio sound wasn’t allowed'],
  ['lost', false, 'Couldn’t capture Studio’s sound'],
  ['lost', true, 'keep Sideband out'],
  ['restricted', false, 'can’t share sound'],
] as const)(
  'keeps video and stop controls available after sound is %s (display %s)',
  (sound, display, message) => {
    const source = display ? 'Screen 1' : 'Studio'
    publish({ source, display })
    render(<StreamControls server="server" channel="room" connected />)
    const details = screen.getByRole('button', { name: 'Share details for ' + source })
    fireEvent.click(details)
    fireEvent.click(screen.getByLabelText('Quality'))
    expect(screen.getByRole('menu')).toBeVisible()
    act(() => publish({ source, display, sound }))
    expect(screen.queryByRole('menu')).toBeNull()
    expect(details).toHaveFocus()
    expect(screen.getByRole('alert')).toHaveTextContent(message)
    expect(screen.getByRole('alert')).toHaveTextContent('Video is still live')
    expect(screen.getByRole('button', { name: 'Sound off' })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Stop sharing' })).toBeEnabled()
    fireEvent.click(screen.getByRole('button', { name: 'Dismiss sound notice' }))
    expect(screen.queryByRole('alert')).toBeNull()
    fireEvent.click(details)
    expect(within(screen.getByRole('dialog')).getByText('Sound off')).toBeVisible()
    expect(api.stop).not.toHaveBeenCalled()
  },
)
it('ignores a late Stop sound result after a new share starts', async () => {
  let finish!: () => void
  vi.mocked(api.stopSound).mockReturnValueOnce(
    new Promise<void>((resolve) => {
      finish = resolve
    }),
  )
  publish()
  render(<StreamControls server="server" channel="room" connected />)
  fireEvent.click(screen.getByRole('button', { name: 'Stop sound' }))
  expect(api.stopSound).toHaveBeenCalledWith('current')
  act(() => publish({ id: 'next' }))
  await act(async () => finish())
  expect(screen.getByRole('button', { name: 'Stop sound' })).toBeEnabled()
  expect(api.stop).not.toHaveBeenCalled()
})
it('offers a single failed-start retry shared by all Watch actions', async () => {
  vi.mocked(api.watch)
    .mockRejectedValueOnce({ message: 'Decoder unavailable' })
    .mockResolvedValue(viewer)
  render(
    <>
      {member}
      {member}
    </>,
  )
  fireEvent.click(screen.getAllByRole('button', { name: 'Watch Mina’s screen' })[0]!)
  expect(api.watch).toHaveBeenCalledWith('server', 7)
  await waitFor(() => expect(useStreams.getState().retry).toEqual({ server: 'server', track: 7 }))
  expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  fireEvent.click(screen.getAllByRole('button', { name: 'Watch Mina’s screen' })[0]!)
  await waitFor(() => expect(useStreams.getState().retry).toBeUndefined())
  expect(await screen.findAllByText('Watching')).toHaveLength(2)
})
it('shows a failed refocus only on its row until a retry from either surface', async () => {
  useStreams.setState(({ views }) => ({
    views: { server: { ...views.server!, watching: [viewer] } },
  }))
  vi.mocked(api.watch)
    .mockRejectedValueOnce({ message: 'Cannot focus window' })
    .mockResolvedValue(viewer)
  render(
    <>
      {member}
      {member}
    </>,
  )
  const [first, second] = screen.getAllByRole('button', { name: /Bring viewer forward/ })
  fireEvent.click(first!)
  expect(await screen.findByRole('alert')).toHaveTextContent('Cannot focus window')
  await act(async () => fireEvent.click(second!))
  expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  expect(screen.getAllByText('Watching')).toHaveLength(2)
})
it.each([
  null,
  { ...voice, channelId: 'other' },
  { ...voice, serverId: 'other' },
  { ...voice, ready: false },
])('requires a live seat in this room (%j)', (active) => {
  useVoiceStore.setState({ active })
  render(member)
  const control = screen.getByRole('button', { name: 'Join to watch Mina’s screen' })
  expect(control).toBeDisabled()
  expect(control).toHaveTextContent('Join to watch')
  fireEvent.click(screen.getByText('LIVE'))
  expect(api.watch).not.toHaveBeenCalled()
})
it('uses one focus stop and shares opening, watching and native close across both rows', async () => {
  let finish!: (label: api.Watching) => void
  vi.mocked(api.watch)
    .mockReturnValueOnce(
      new Promise((resolve) => {
        finish = resolve
      }),
    )
    .mockResolvedValue(viewer)
  render(
    <>
      {member}
      {member}
    </>,
  )
  const buttons = screen.getAllByRole('button', { name: 'Watch Mina’s screen' })
  const badge = screen.getAllByText('LIVE')[0]!
  expect(badge.closest('button')).toBe(buttons[0])
  expect(badge.tabIndex).toBe(-1)
  fireEvent.click(badge)
  expect(screen.getAllByText('Opening…')).toHaveLength(2)
  expect(buttons[1]).toHaveAttribute('aria-busy', 'true')
  fireEvent.click(buttons[1]!)
  expect(api.watch).toHaveBeenCalledTimes(1)
  await act(async () => finish(viewer))
  const watching = screen.getAllByRole('button', {
    name: 'Watching Mina’s screen. Bring viewer forward',
  })
  expect(watching).toHaveLength(2)
  await act(async () => fireEvent.click(watching[1]!))
  expect(api.watch).toHaveBeenCalledTimes(2)
  expect(api.watch).toHaveBeenLastCalledWith('server', 7)
  act(() =>
    useStreams.setState(({ views }) => ({ views: { server: { ...views.server!, watching: [] } } })),
  )
  expect(screen.getAllByRole('button', { name: 'Watch Mina’s screen' })).toHaveLength(2)
})
const displays: api.Source[] = [
  {
    quality,
    sound: true,
    id: 'display:1',
    kind: 'display',
    label: 'Screen 1 · Built-in display',
    detail: '1920 × 1080',
    icon: null,
  },
  {
    quality,
    sound: true,
    id: 'window:8',
    kind: 'window',
    label: 'Studio',
    detail: 'Night Shift',
    icon: 'data:image/png;base64,iVBORw0KGgo=',
  },
]

it('keeps an unsupported source video-only without losing the sound choice', async () => {
  vi.mocked(api.sources).mockResolvedValue(
    displays.map((item) => ({ ...item, sound: item.kind === 'window' })),
  )
  const close = vi.fn()
  render(<SourcePicker server="server" channel="room" allowed close={close} />)
  const display = await screen.findByRole('radio', { name: /Built-in display/ })
  const sound = screen.getByRole('switch', { name: 'Share sound' })
  fireEvent.click(display)
  expect(sound).toBeDisabled()
  expect(sound).not.toBeChecked()
  expect(sound).toHaveAccessibleDescription(/can’t exclude/)
  fireEvent.click(screen.getByRole('tab', { name: 'Windows' }))
  expect(sound).toBeChecked()
  fireEvent.click(screen.getByRole('radio', { name: /Studio/ }))
  expect(sound).toHaveAccessibleDescription(/Other Studio windows/)
  fireEvent.click(screen.getByRole('tab', { name: 'Screens' }))
  fireEvent.click(screen.getByRole('radio', { name: /Built-in display/ }))
  expect(api.start).not.toHaveBeenCalled()
  fireEvent.click(screen.getByRole('button', { name: 'Share' }))
  await waitFor(() => expect(close).toHaveBeenCalledOnce())
  expect(api.start).toHaveBeenCalledWith('server', 'room', 'display:1', '1080p30', true, false)
})

it('requests previews only on the active tab, clears selection and ignores old results', async () => {
  vi.mocked(api.sources).mockResolvedValue(displays)
  let finish!: (url: string) => void
  const old = new Promise<string>((resolve) => {
    finish = resolve
  })
  vi.mocked(api.preview).mockReturnValueOnce(old).mockRejectedValueOnce(new Error('Closed'))
  const close = vi.fn()
  render(<SourcePicker server="server" channel="room" allowed close={close} />)
  fireEvent.click(await screen.findByRole('radio', { name: /Built-in display/ }))
  expect(api.preview).toHaveBeenCalledExactlyOnceWith('display:1')
  fireEvent.click(screen.getByRole('tab', { name: 'Windows' }))
  expect(screen.getByRole('button', { name: 'Share' })).toBeDisabled()
  expect(await screen.findByText('Preview unavailable')).toBeVisible()
  expect(api.preview).toHaveBeenLastCalledWith('window:8')
  await act(async () => finish('data:image/jpeg;base64,late'))
  expect(screen.getByText('Preview unavailable')).toBeVisible()
  const window = screen.getByRole('radio', { name: /Studio, Night Shift/ })
  fireEvent.click(window)
  fireEvent.keyDown(window, { key: 'Enter' })
  await waitFor(() => expect(close).toHaveBeenCalledOnce())
  expect(api.start).toHaveBeenCalledWith('server', 'room', 'window:8', '1080p30', true, true)
  expect(JSON.parse(localStorage.getItem('sideband.share.server')!)).toEqual({
    preset: '1080p30',
    cursor: true,
  })
})

it('does not remember a cancelled portal request or restore a source on another server', async () => {
  const open = (server: string) =>
    render(<SourcePicker server={server} channel="room" allowed close={vi.fn()} />)
  localStorage.setItem('sideband.share.first', JSON.stringify({ preset: '720p30', cursor: false }))
  const a = open('first')
  expect(await screen.findByRole('radio')).not.toBeChecked()
  expect(screen.getByLabelText('Quality')).toHaveTextContent('720p · 30 FPS')
  expect(screen.getByLabelText('Show cursor')).not.toBeChecked()
  expect(screen.queryByRole('tab')).toBeNull()
  a.unmount()
  localStorage.setItem('sideband.share.second', '{')
  const b = open('second')
  expect(await screen.findByRole('radio')).not.toBeChecked()
  expect(screen.getByLabelText('Quality')).toHaveTextContent('Recommended')
  expect(screen.getByLabelText('Show cursor')).toBeChecked()
  vi.mocked(api.start).mockRejectedValueOnce(new Error('Portal cancelled'))
  fireEvent.click(screen.getByRole('radio'))
  fireEvent.click(screen.getByLabelText('Quality'))
  fireEvent.click(screen.getByRole('menuitemradio', { name: /1080p · 60/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Share' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('Portal cancelled')
  expect(api.preview).not.toHaveBeenCalled()
  b.unmount()
  open('second')
  expect(await screen.findByRole('radio')).not.toBeChecked()
  expect(screen.getByLabelText('Quality')).toHaveTextContent('Recommended')
})

it('shows macOS instructions only for a missing grant and removes them on refresh', async () => {
  vi.mocked(api.sources)
    .mockRejectedValueOnce({ code: 'screen_recording' })
    .mockRejectedValueOnce({ code: 'screen_share', message: 'Source disconnected' })
  render(<SourcePicker server="server" channel="room" allowed close={vi.fn()} />)
  expect(await screen.findByRole('alert')).toHaveTextContent('System Settings')
  expect(screen.queryByRole('tab')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Refresh' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('Source disconnected')
  expect(screen.queryByText(/System Settings/)).toBeNull()
  expect(screen.getByRole('button', { name: 'Share' })).toBeDisabled()
})

it('uses the recommendation first and keeps manual choices while changing sources', async () => {
  vi.mocked(api.sources).mockResolvedValue(
    displays.map((d) => ({ ...d, quality: { ...quality, recommended: '1080p60' } })),
  )
  render(<SourcePicker server="server" channel="room" allowed close={vi.fn()} />)
  fireEvent.click(await screen.findByRole('radio'))
  const button = screen.getByLabelText('Quality')
  expect(button).toHaveTextContent('1080p · 60')
  fireEvent.click(button)
  const active = screen.getByRole('menuitemradio', { checked: true })
  expect(active).toHaveFocus()
  fireEvent.keyDown(active, { key: 'ArrowDown' })
  expect(screen.getByRole('menuitemradio', { name: /1440p · 30/ })).toHaveFocus()
  fireEvent.keyDown(active, { key: 'Escape' })
  expect(button).toHaveFocus()
  expect(screen.queryByRole('menu')).toBeNull()
  fireEvent.click(button)
  fireEvent.click(screen.getByRole('menuitemradio', { name: /1440p · 30/ }))
  fireEvent.click(screen.getByRole('tab', { name: 'Windows' }))
  fireEvent.click(screen.getByRole('radio'))
  expect(button).toHaveTextContent('1440p · 30')
  expect(localStorage.getItem('sideband.share.server')).toBeNull()
})
it('uses a supported alternative to a saved quality and explains why', async () => {
  localStorage.setItem(
    'sideband.share.server',
    JSON.stringify({ preset: '1440p60', cursor: false }),
  )
  vi.mocked(api.sources).mockResolvedValue(
    displays.map((d) => ({ ...d, quality: { ...quality, available: ['1080p30', '720p30'] } })),
  )
  render(<SourcePicker server="server" channel="room" allowed close={vi.fn()} />)
  fireEvent.click(await screen.findByRole('radio'))
  expect(screen.getByText(/saved quality is unavailable/)).toBeVisible()
  fireEvent.click(screen.getByLabelText('Quality'))
  expect(screen.getByRole('menuitemradio', { name: /1440p · 60/ })).toBeDisabled()
  expect(screen.getByRole('menuitemradio', { checked: true })).toHaveTextContent('1080p · 30')
})

it('offers all working choices when none fits the recommended budget', async () => {
  vi.mocked(api.sources).mockResolvedValueOnce([
    {
      ...displays[0]!,
      quality: { ...quality, available: ['1080p30', '1440p30'], recommended: null },
    },
  ])
  render(<SourcePicker server="server" channel="room" allowed close={vi.fn()} />)
  fireEvent.click(await screen.findByRole('radio'))
  const control = screen.getByLabelText('Quality')
  expect(control).toHaveTextContent('1080p · 30 FPS')
  fireEvent.click(control)
  fireEvent.click(screen.getByRole('menuitemradio', { name: /1440p · 30/ }))
  expect(control).toHaveTextContent('1440p · 30 FPS')
  expect(screen.getByRole('button', { name: 'Share' })).toBeEnabled()
})

it('retries a failed check without sharing, offers help and uses the only working preset', async () => {
  const unavailable = { ...displays[0]!, quality: { ...quality, recommended: null, available: [] } }
  vi.mocked(api.sources)
    .mockResolvedValueOnce([unavailable])
    .mockResolvedValueOnce([{ ...unavailable, reselected: true, id: 'second' }])
    .mockResolvedValueOnce([
      {
        ...unavailable,
        reselected: true,
        id: 'third',
        quality: { ...quality, recommended: null, available: ['720p30'] },
      },
    ])
  render(<SourcePicker server="server" channel="room" allowed close={vi.fn()} />)
  fireEvent.click(await screen.findByRole('radio'))
  const share = screen.getByRole('button', { name: 'Share' })
  expect(share).toBeDisabled()
  expect(screen.getByText('Couldn’t prepare screen sharing.')).toBeVisible()
  expect(screen.queryByText('Get help')).toBeNull()
  fireEvent.click(screen.getByRole('switch'))
  fireEvent.click(screen.getByText('Try again'))
  expect(api.sources).toHaveBeenLastCalledWith('server', true, 'display:1', undefined)
  expect(await screen.findByText('Get help')).toBeVisible()
  expect(screen.getByRole('radio')).toBeChecked()
  fireEvent.click(screen.getByText('Try again'))
  expect(await screen.findByText(/only available quality/)).toBeVisible()
  expect(api.sources).toHaveBeenLastCalledWith('server', true, 'second', undefined)
  expect(screen.getByLabelText('Quality')).not.toHaveAttribute('aria-haspopup')
  expect(screen.getByRole('switch')).not.toBeChecked()
  expect(share).toBeEnabled()
  expect(api.start).not.toHaveBeenCalled()
  fireEvent.click(share)
  await waitFor(() =>
    expect(api.start).toHaveBeenCalledWith('server', 'room', 'third', '720p30', true, false),
  )
})

it('does not restore a disappeared source by its label or start a different source', async () => {
  vi.mocked(api.sources)
    .mockResolvedValueOnce([{ ...displays[0]!, quality: { ...quality, available: [] } }])
    .mockResolvedValueOnce(displays)
  render(<SourcePicker server="server" channel="room" allowed close={vi.fn()} />)
  fireEvent.click(await screen.findByRole('radio'))
  fireEvent.click(screen.getByText('Try again'))
  expect(await screen.findByRole('alert')).toHaveTextContent(/no longer available/)
  expect(screen.getByRole('radio')).not.toBeChecked()
  expect(screen.getByRole('button', { name: 'Share' })).toBeDisabled()
  expect(api.start).not.toHaveBeenCalled()
})

it('keeps the live quality on rejection and remembers only a successful retry', async () => {
  publish({ quality: { ...quality, available: ['720p30', '1080p30'] } })
  vi.mocked(api.change).mockRejectedValueOnce(new Error('encoder busy')).mockResolvedValueOnce()
  render(<StreamControls server="server" channel="room" connected />)
  fireEvent.click(screen.getByRole('button', { name: /Share details/ }))
  const button = screen.getByLabelText('Quality')
  fireEvent.click(button)
  expect(screen.getByRole('menuitemradio', { name: /1440p · 60/ })).toBeDisabled()
  fireEvent.click(screen.getByRole('menuitemradio', { name: /720p/ }))
  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Couldn’t switch to 720p. You’re still sharing at 1080p.',
  )
  expect(button).toHaveTextContent('Quality')
  expect(screen.getByText('1080p')).toBeVisible()
  expect(localStorage.getItem('sideband.share.server')).toBeNull()
  fireEvent.keyDown(button, { key: 'ArrowUp' })
  fireEvent.click(screen.getByRole('menuitemradio', { name: /720p/ }))
  expect(await screen.findByText('720p')).toBeVisible()
  expect(api.change).toHaveBeenLastCalledWith('server', 'current', '720p30')
  expect(JSON.parse(localStorage.getItem('sideband.share.server')!)).toEqual({
    preset: '720p30',
    cursor: true,
  })
  expect(useStreams.getState().views.server?.share).toMatchObject({
    viewers: 2,
    state: 'sharing',
    sound: 'on',
  })
})

it('keeps minimized quality private until the original window successfully resumes', async () => {
  publish({
    state: 'paused',
    display: false,
    source: 'Studio',
    sound: 'off',
    reason: 'minimized',
    resumeSound: true,
  })
  vi.mocked(api.change).mockResolvedValueOnce()
  render(<StreamControls server="server" channel="room" connected />)
  fireEvent.click(screen.getByRole('button', { name: /Share details/ }))
  fireEvent.click(screen.getByLabelText('Quality'))
  fireEvent.click(screen.getByRole('menuitemradio', { name: /720p/ }))
  await waitFor(() => expect(screen.getByLabelText('Quality')).toHaveTextContent('720p'))
  const pending = useStreams.getState().views.server!.share!
  expect(pending).toMatchObject({
    state: 'paused',
    sound: 'off',
    resumeSound: true,
    viewers: 2,
    preset: '1080p30',
    resumePreset: '720p30',
  })
  act(() => publish({ ...pending, reason: null }))
  expect(api.privacy).not.toHaveBeenCalled()
  vi.mocked(api.privacy).mockRejectedValueOnce(new Error('could not start encoder'))
  fireEvent.click(screen.getByRole('button', { name: 'Resume Studio' }))
  expect(await screen.findByText('Studio couldn’t start')).toBeVisible()
  expect(screen.getByLabelText('Quality')).toHaveTextContent('720p')
  expect(localStorage.getItem('sideband.share.server')).toBeNull()
  act(() => publish({ id: 'replacement', source: 'Screen 2' }))
  expect(screen.getByLabelText('Quality')).toHaveTextContent('Quality')
  expect(localStorage.getItem('sideband.share.server')).toBeNull()
})

it('isolates pending quality requests and delayed replies across source changes', async () => {
  publish()
  let first!: () => void
  let second!: () => void
  vi.mocked(api.change)
    .mockReturnValueOnce(
      new Promise((resolve) => {
        first = resolve
      }),
    )
    .mockReturnValueOnce(
      new Promise((resolve) => {
        second = resolve
      }),
    )
  render(<StreamControls server="server" channel="room" connected />)
  fireEvent.click(screen.getByRole('button', { name: /Share details/ }))
  fireEvent.click(screen.getByLabelText('Quality'))
  fireEvent.click(screen.getByRole('menuitemradio', { name: /720p/ }))
  expect(screen.getByText('Applying…')).toBeVisible()
  act(() => publish({ id: 'paused', state: 'paused' }))
  expect(screen.queryByLabelText('Quality')).toBeNull()
  act(() => publish({ id: 'second', source: 'Screen 2' }))
  fireEvent.click(screen.getByLabelText('Quality'))
  fireEvent.click(screen.getByRole('menuitemradio', { name: /1440p · 30/ }))
  expect(api.change).toHaveBeenLastCalledWith('server', 'second', '1440p30')
  await act(async () => first())
  expect(screen.getByText('Applying…')).toBeVisible()
  expect(localStorage.getItem('sideband.share.server')).toBeNull()
  await act(async () => second())
  expect(screen.getByText('1440p')).toBeVisible()
})

it('opens previews only after Pause, preserves an explicit opt-out and never resumes on cancel', async () => {
  publish({ source: 'Studio', display: false })
  const live = useStreams.getState().views.server!.share!
  let pause!: (next: api.Share) => void
  vi.mocked(api.privacy).mockReturnValueOnce(
    new Promise((resolve) => {
      pause = resolve
    }),
  )
  const one: api.Source = {
    id: 'same',
    kind: 'window',
    label: 'Studio',
    detail: 'Other',
    quality,
    sound: true,
    keepSound: true,
    icon: null,
  }
  vi.mocked(api.sources).mockResolvedValueOnce([
    one,
    { ...one, id: 'different', detail: 'Restarted', keepSound: false },
    { ...one, id: 'screen', label: 'Screen 1', kind: 'display', keepSound: false },
  ])
  vi.mocked(api.preview).mockResolvedValue('')
  render(<StreamControls server="server" channel="room" connected />)
  fireEvent.click(screen.getByRole('button', { name: 'Share details for Studio' }))
  fireEvent.click(screen.getByRole('button', { name: 'Change source' }))
  expect(api.privacy).toHaveBeenCalledWith('current', true)
  expect(api.sources).not.toHaveBeenCalled()
  expect(api.preview).not.toHaveBeenCalled()
  await act(async () =>
    pause({ ...live, state: 'paused', id: 'paused', sound: 'off', resumeSound: true }),
  )
  fireEvent.click(await screen.findByLabelText('Studio, Other'))
  expect(api.sources).toHaveBeenCalledWith('server', false, undefined, 'paused')
  const sound = screen.getByRole('switch', { name: 'Share sound' })
  expect(sound).toBeChecked()
  fireEvent.click(screen.getByLabelText('Studio, Restarted'))
  expect(sound).not.toBeChecked()
  fireEvent.click(screen.getByLabelText('Studio, Other'))
  fireEvent.click(sound)
  fireEvent.click(screen.getByRole('tab', { name: 'Screens' }))
  fireEvent.click(screen.getByLabelText('Screen 1, Other'))
  expect(sound).not.toBeChecked()
  fireEvent.click(sound)
  fireEvent.click(screen.getByRole('tab', { name: 'Windows' }))
  fireEvent.click(screen.getByLabelText('Studio, Other'))
  expect(sound).not.toBeChecked()
  window.dispatchEvent(new Event('sideband-toggle-sharing'))
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
  expect(screen.getByRole('button', { name: 'Resume' })).toBeEnabled()
  expect(api.privacy).toHaveBeenCalledOnce()
  expect(api.start).not.toHaveBeenCalled()
})
it.each(['closed', 'minimized', 'access'] as const)(
  'does not resume a source when %s, even by shortcut',
  (reason) => {
    publish({ state: 'paused', reason })
    render(<StreamControls server="server" channel="room" connected />)
    expect(screen.getByRole('button', { name: 'Resume' })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Change source' })).toBeEnabled()
    window.dispatchEvent(new Event('sideband-toggle-sharing'))
    act(() => publish({ state: 'paused', reason: null }))
    expect(screen.getByRole('button', { name: 'Resume' })).toBeEnabled()
    window.dispatchEvent(new CustomEvent('sideband-toggle-sharing', { detail: 'previous' }))
    expect(api.privacy).not.toHaveBeenCalled()
  },
)
it('confirms a new display silently and keeps the previous source private after failure', async () => {
  publish({ state: 'paused', display: false, source: 'Studio', sound: 'off', resumeSound: true })
  vi.mocked(api.sources).mockResolvedValueOnce([
    {
      id: 'screen',
      kind: 'display',
      label: 'Screen 1',
      detail: 'External',
      quality,
      sound: true,
      icon: null,
    },
  ])
  vi.mocked(api.privacy).mockRejectedValueOnce(new Error('unavailable'))
  render(<StreamControls server="server" channel="room" connected />)
  fireEvent.click(screen.getByRole('button', { name: /Share details/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Choose another source' }))
  fireEvent.click(await screen.findByRole('tab', { name: 'Screens' }))
  fireEvent.click(await screen.findByLabelText('Screen 1, External'))
  fireEvent.click(screen.getByText('Resume', { selector: 'dialog button' }))
  const recovery = await screen.findByRole('dialog', { name: 'Sharing paused' })
  expect(recovery).toHaveFocus()
  expect(recovery).toHaveTextContent('Screen 1 couldn’t start')
  expect(recovery).toHaveTextContent('Picture and sound are paused.')
  expect(within(recovery).queryByLabelText('Quality')).toBeNull()
  const resume = within(recovery).getByRole('button', { name: 'Resume Studio' })
  expect(resume).toHaveAccessibleDescription('Resume with Studio sound.')
  expect(api.privacy).toHaveBeenCalledWith('current', false, {
    source: 'screen',
    sound: false,
    cursor: true,
    preset: '1080p30',
  })
  expect(api.start).not.toHaveBeenCalled()
  expect(localStorage.getItem('sideband.share.server')).toBeNull()
  const prior = useStreams.getState().views.server!.share!
  vi.mocked(api.privacy).mockResolvedValueOnce({ ...prior, id: 'resumed', state: 'sharing' })
  fireEvent.click(resume)
  expect(await screen.findByRole('button', { name: 'Pause' })).toBeEnabled()
  expect(api.privacy).toHaveBeenLastCalledWith('current', false)
  expect(screen.queryByText(/Studio is still paused/)).toBeNull()
})

it('keeps Stop available after repeat failures, then starts fresh without leaving voice', async () => {
  publish({ state: 'paused', source: 'Screen 1', sound: 'off' })
  vi.mocked(api.sources).mockResolvedValue([{ ...displays[0]!, label: 'Screen 2' }])
  vi.mocked(api.privacy)
    .mockRejectedValueOnce(new Error('source unavailable'))
    .mockRejectedValueOnce(new Error('source unavailable'))
  vi.mocked(api.stop).mockResolvedValue()
  render(<StreamControls server="server" channel="room" connected />)
  fireEvent.click(screen.getByRole('button', { name: /Share details/ }))
  for (let attempt = 0; attempt < 2; attempt++) {
    fireEvent.click(screen.getByRole('button', { name: 'Choose another source' }))
    fireEvent.click(await screen.findByRole('radio'))
    fireEvent.click(screen.getByText('Resume', { selector: 'dialog button' }))
    expect(await screen.findByText('Screen 2 couldn’t start')).toBeVisible()
    expect(api.start).not.toHaveBeenCalled()
  }
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Stop sharing' }))
  expect(api.stop).toHaveBeenCalledOnce()
  act(() => publish({ state: 'stopped' }))
  fireEvent.click(screen.getByRole('button', { name: 'Share screen' }))
  fireEvent.click(await screen.findByRole('radio'))
  fireEvent.click(screen.getByRole('button', { name: 'Share' }))
  await waitFor(() => expect(api.start).toHaveBeenCalledOnce())
  expect(api.privacy).toHaveBeenCalledTimes(2)
  expect(useVoiceStore.getState().active).toEqual(voice)
})

it('keeps failure available after dismissal and removes Resume when the original goes away', async () => {
  publish({ state: 'paused', source: 'Screen 1', sound: 'off' })
  vi.mocked(api.sources).mockResolvedValue([{ ...displays[0]!, label: 'Screen 2' }])
  vi.mocked(api.privacy).mockRejectedValueOnce(new Error('start failed'))
  render(<StreamControls server="server" channel="room" connected />)
  const details = screen.getByRole('button', { name: /Share details/ })
  fireEvent.click(details)
  fireEvent.click(screen.getByRole('button', { name: 'Choose another source' }))
  fireEvent.click(await screen.findByRole('radio'))
  fireEvent.click(screen.getByText('Resume', { selector: 'dialog button' }))
  const panel = await screen.findByRole('dialog', { name: 'Sharing paused' })
  fireEvent.keyDown(panel, { key: 'Escape' })
  expect(details).toHaveFocus()
  expect(screen.getByText(/Screen 1 is still paused/)).toBeVisible()
  fireEvent.click(details)
  expect(screen.getByText('Screen 2 couldn’t start')).toBeVisible()
  act(() => publish({ state: 'paused', reason: 'closed', source: 'Screen 1', sound: 'off' }))
  const missing = within(screen.getByRole('dialog'))
  expect(missing.getByText('Screen 1 is unavailable')).toBeVisible()
  expect(missing.queryByRole('button', { name: /Resume/ })).toBeNull()
  expect(screen.getByRole('button', { name: 'Resume' })).toBeDisabled()
  expect(missing.getByRole('button', { name: 'Stop sharing' })).toBeEnabled()
  fireEvent.click(missing.getByRole('button', { name: 'Choose another source' }))
  fireEvent.click(await screen.findByRole('radio'))
  const prior = useStreams.getState().views.server!.share!
  vi.mocked(api.privacy).mockResolvedValueOnce({
    ...prior,
    state: 'sharing',
    source: 'Screen 2',
    reason: null,
    id: 'replacement',
  })
  fireEvent.click(screen.getByText('Resume', { selector: 'dialog button' }))
  expect(await screen.findByRole('button', { name: 'Share details for Screen 2' })).toBeVisible()
  expect(api.privacy).toHaveBeenCalledTimes(2)
  expect(api.start).not.toHaveBeenCalled()
})

it('offers recovery again when explicitly resuming the original fails', async () => {
  publish({ state: 'paused', source: 'Screen 1', sound: 'off' })
  vi.mocked(api.privacy).mockRejectedValueOnce(new Error('private driver failure'))
  render(<StreamControls server="server" channel="room" connected />)
  fireEvent.click(screen.getByRole('button', { name: 'Resume' }))
  const panel = await screen.findByRole('dialog', { name: 'Sharing paused' })
  expect(panel).toHaveTextContent('Screen 1 couldn’t start')
  expect(panel).not.toHaveTextContent('private driver failure')
  expect(within(panel).getByRole('button', { name: 'Resume Screen 1' })).toBeEnabled()
})

it('cancels a pending switch before a delayed capture can publish', async () => {
  publish({ state: 'paused', source: 'Studio', display: false, sound: 'off' })
  vi.mocked(api.sources).mockResolvedValueOnce([
    {
      id: 'new',
      kind: 'window',
      label: 'Notes',
      detail: 'Example',
      quality,
      sound: true,
      icon: null,
    },
  ])
  let cancelled!: () => void
  vi.mocked(api.privacy).mockReturnValueOnce(
    new Promise((_, reject) => {
      cancelled = () => reject(new Error('Cancelled'))
    }),
  )
  vi.mocked(api.cancelChange).mockImplementationOnce(async () => cancelled())
  render(<StreamControls server="server" channel="room" connected />)
  fireEvent.click(screen.getByRole('button', { name: /Share details/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Choose another source' }))
  fireEvent.click(await screen.findByLabelText('Notes, Example'))
  fireEvent.click(screen.getByText('Resume', { selector: 'dialog button' }))
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  expect(api.cancelChange).toHaveBeenCalledWith('current')
  expect(screen.getByRole('button', { name: 'Resume' })).toBeEnabled()
  expect(screen.queryByText(/couldn’t start/)).toBeNull()
})

it('ignores a switch reply after Stop and a fresh share on the same server', async () => {
  publish({ state: 'paused', source: 'Screen 2', sound: 'off' })
  const prior = useStreams.getState().views.server!.share!
  vi.mocked(api.sources).mockResolvedValueOnce(displays)
  let complete!: (share: api.Share) => void
  vi.mocked(api.privacy).mockReturnValueOnce(
    new Promise((resolve) => {
      complete = resolve
    }),
  )
  render(<StreamControls server="server" channel="room" connected />)
  fireEvent.click(screen.getByRole('button', { name: /Share details/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Choose another source' }))
  fireEvent.click(await screen.findByRole('radio'))
  fireEvent.click(screen.getByText('Resume', { selector: 'dialog button' }))
  expect(api.privacy).toHaveBeenCalledOnce()
  act(() => publish({ state: 'stopped' }))
  act(() => publish({ id: 'fresh', source: 'Notes', preset: '720p30' }))
  await act(async () => complete({ ...prior, state: 'sharing', source: 'Screen 1', id: 'late' }))
  expect(screen.getByRole('button', { name: 'Share details for Notes' })).toBeEnabled()
  expect(localStorage.getItem('sideband.share.server')).toBeNull()
})

it('hides message previews before the native worker starts and rolls back a failed start', async () => {
  function ExamplePreview() {
    return useStreams(isBroadcasting) ? null : <span>Private alert</span>
  }
  render(<ExamplePreview />)
  expect(screen.getByText('Private alert')).toBeVisible()
  vi.mocked(api.start).mockImplementationOnce(async () => {
    expect(screen.queryByText('Private alert')).toBeNull()
    throw new Error('Permission was declined')
  })
  await act(async () => {
    await expect(startSharing('server', 'room', 'display', '720p30', true, false)).rejects.toThrow(
      'Permission was declined',
    )
  })
  expect(screen.getByText('Private alert')).toBeVisible()
  await act(async () => startSharing('server', 'room', 'display', '720p30', true, false))
  expect(screen.queryByText('Private alert')).toBeNull()
})
