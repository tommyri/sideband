import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { SourcePicker } from './SourcePicker'
import { StreamControls, WatchStream } from './StreamControls'
import { useStreams } from './store'
import { useVoiceStore } from '../voice/store'
import * as api from './api'
vi.mock('./api', async (importOriginal) => ({
  ...(await importOriginal<typeof api>()),
  sources: vi.fn(),
  preview: vi.fn(),
  start: vi.fn(),
  stop: vi.fn(),
  watch: vi.fn(),
}))
const share = { track: 7, user: 'friend', channel: 'room' }
const voice = { serverId: 'server', channelId: 'room', muted: false, deafened: false, ready: true }
const member = <WatchStream server="server" share={share} name="Mina" />
beforeEach(() => {
  vi.clearAllMocks()
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '')
  }
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open')
  }
  vi.mocked(api.sources).mockResolvedValue([
    { id: 'portal', label: 'Choose with system picker', kind: 'portal' },
  ])
  vi.mocked(api.start).mockResolvedValue()
  useStreams.setState({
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
  const start = screen.getByRole('button', { name: 'Share selected source' })
  expect(start).toBeDisabled()
  fireEvent.click(await screen.findByLabelText(/Choose with system picker/))
  fireEvent.change(screen.getByLabelText('Quality'), { target: { value: '720p30' } })
  fireEvent.click(screen.getByLabelText('Show cursor'))
  fireEvent.click(start)
  await waitFor(() =>
    expect(api.start).toHaveBeenCalledWith('server', 'room', 'portal', '720p30', false),
  )
  expect(close).toHaveBeenCalledOnce()
  expect(api.preview).not.toHaveBeenCalled()
})
it('blocks sharing after permission loss while the picker is open', async () => {
  const props = { server: 'server', channel: 'room', close: vi.fn() }
  const { rerender } = render(<SourcePicker {...props} allowed />)
  fireEvent.click(await screen.findByLabelText(/Choose with system picker/))
  rerender(<SourcePicker {...props} allowed={false} />)
  expect(screen.getByRole('button', { name: 'Share selected source' })).toBeDisabled()
  expect(screen.getByRole('alert')).toHaveTextContent('STREAM permission')
  expect(api.start).not.toHaveBeenCalled()
})
it('surfaces capture permission errors and permits retry', async () => {
  vi.mocked(api.sources).mockRejectedValueOnce({ message: 'Screen Recording access denied' })
  render(<SourcePicker server="server" channel="room" allowed close={vi.fn()} />)
  expect(await screen.findByRole('alert')).toHaveTextContent('Screen Recording access denied')
  fireEvent.click(screen.getByRole('button', { name: 'Refresh sources' }))
  expect(await screen.findByLabelText(/Choose with system picker/)).toBeVisible()
})
it('gates Share screen and exposes aggregate viewer count and Stop', () => {
  useStreams.setState({
    views: { server: { canShare: false, tracks: [], share: null, watching: [] } },
  })
  const { unmount } = render(<StreamControls server="server" channel="room" connected />)
  expect(screen.getByRole('button', { name: 'Share screen' })).toBeDisabled()
  unmount()
  useStreams.setState({
    views: {
      server: {
        canShare: true,
        tracks: [],
        watching: [],
        share: {
          server: 'server',
          channel: 'room',
          source: 'Display',
          state: 'sharing',
          viewers: 2,
          renditions: '1 on low rendition · 4.0 Mb/s',
          error: null,
        },
      },
    },
  })
  render(<StreamControls server="server" channel="room" connected />)
  expect(screen.getByRole('status')).toHaveTextContent('2 watching')
  expect(screen.getByText('1 on low rendition · 4.0 Mb/s')).toBeInTheDocument()
  vi.mocked(api.stop).mockResolvedValue()
  fireEvent.click(screen.getByRole('button', { name: 'Stop sharing' }))
  expect(api.stop).toHaveBeenCalledOnce()
})
it('reports a failed open on the initiating row and allows retry', async () => {
  vi.mocked(api.watch)
    .mockRejectedValueOnce({ message: 'Decoder unavailable' })
    .mockResolvedValue('viewer')
  render(
    <>
      {member}
      {member}
    </>,
  )
  fireEvent.click(screen.getAllByRole('button', { name: 'Watch Mina’s screen' })[0]!)
  expect(api.watch).toHaveBeenCalledWith('server', 7)
  expect(await screen.findByRole('alert')).toHaveTextContent('Decoder unavailable')
  fireEvent.click(screen.getAllByRole('button', { name: 'Watch Mina’s screen' })[0]!)
  await waitFor(() => expect(screen.queryByRole('alert')).not.toBeInTheDocument())
  expect(await screen.findAllByText('Watching')).toHaveLength(2)
})
it('shows a failed refocus only on its row until a retry from either surface', async () => {
  useStreams.setState(({ views }) => ({ views: { server: { ...views.server!, watching: [7] } } }))
  vi.mocked(api.watch)
    .mockRejectedValueOnce({ message: 'Cannot focus window' })
    .mockResolvedValue('viewer')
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
  let finish!: (label: string) => void
  vi.mocked(api.watch)
    .mockReturnValueOnce(
      new Promise((resolve) => {
        finish = resolve
      }),
    )
    .mockResolvedValue('viewer')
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
  await act(async () => finish('viewer'))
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
