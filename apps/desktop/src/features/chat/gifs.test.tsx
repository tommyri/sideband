import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { invokeBridge } from '../../lib/tauri'
import { sendMessage } from '../../lib/api'
import { Composer } from './Composer'
import { GifMedia } from './GifMedia'
import { updateDraft } from './navigation'
import { useDisplay } from '../display/preferences'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../../lib/api', () => ({ sendMessage: vi.fn() }))
const gif = { id: '2026', title: 'Sunset' }
const clip = { title: gif.title, base64: btoa('clip'), mime: 'video/mp4' }
let show: (visible: boolean) => void
const play = vi.fn(async () => {})
const pause = vi.fn()
const revoke = vi.fn()
beforeEach(() => {
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(callback: (entries: { isIntersecting: boolean }[]) => void) {
        show = (isIntersecting) => act(() => callback([{ isIntersecting }]))
      }
      observe() {}
      disconnect() {}
    },
  )
  vi.stubGlobal(
    'URL',
    class extends URL {
      static createObjectURL = () => 'blob:local'
      static revokeObjectURL = revoke
    },
  )
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(play)
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(pause)
  vi.mocked(invokeBridge).mockReset().mockResolvedValue(clip)
})
afterEach(() => {
  cleanup()
  useDisplay.setState({ autoplayGifs: true })
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  vi.clearAllMocks()
})

it('waits for visibility, stops offscreen and keeps an explicit pause across virtual rows', async () => {
  const row = <GifMedia server="s" identity="s/user/room/id" id={gif.id} />
  const first = render(row)
  expect(invokeBridge).not.toHaveBeenCalled()
  show(true)
  await waitFor(() => expect(play).toHaveBeenCalledOnce())
  expect(invokeBridge).toHaveBeenCalledWith('gif_media', {
    serverId: 's',
    gifId: gif.id,
    small: false,
  })
  show(false)
  expect(pause).toHaveBeenCalledOnce()
  show(true)
  expect(play).toHaveBeenCalledTimes(2)
  fireEvent.click(screen.getByRole('button', { name: 'Pause' }))
  first.unmount()
  expect(revoke).toHaveBeenCalledWith('blob:local')
  render(row)
  show(true)
  await screen.findByText(/Sunset/)
  expect(play).toHaveBeenCalledTimes(2)
  fireEvent.click(screen.getByRole('button', { name: 'Play' }))
  expect(play).toHaveBeenCalledTimes(3)
  act(() => useDisplay.setState({ autoplayGifs: false }))
  expect(screen.getByRole('button', { name: 'Play' })).toBeEnabled()
})
it('offers a retry for temporary errors and leaves withdrawn items still', async () => {
  vi.mocked(invokeBridge).mockRejectedValueOnce(new Error('offline')).mockResolvedValueOnce(null)
  render(<GifMedia server="s" id={gif.id} />)
  show(true)
  fireEvent.click(await screen.findByText('Try again'))
  await screen.findByText('This GIF is no longer on Gifbox.')
  show(false)
  show(true)
  expect(invokeBridge).toHaveBeenCalledTimes(2)
  expect(play).not.toHaveBeenCalled()
})
it('keeps GIF-only drafts scoped, rechecks permissions and reuses the nonce after a failure', async () => {
  const key = 'gif-only'
  updateDraft(key, { gif })
  vi.mocked(sendMessage).mockRejectedValueOnce(new Error('Disconnected')).mockResolvedValue('sent')
  const form = (draftIdentity: string, canAttach = true, postingBlocked = false) => (
    <Composer
      key={draftIdentity}
      draftIdentity={draftIdentity}
      server="s"
      channel="c"
      disabled={false}
      canAttach={canAttach}
      postingBlocked={postingBlocked}
      target={null}
      cancel={() => {}}
      sent={() => {}}
    />
  )
  const view = render(form(key, false))
  const send = () => screen.getByRole('button', { name: 'Send' })
  expect(send()).toBeDisabled()
  expect(screen.getByRole('button', { name: 'GIF' })).toBeDisabled()
  view.rerender(form('other'))
  expect(screen.queryByText('Sunset')).toBeNull()
  view.rerender(form(key, true, true))
  expect(send()).toBeDisabled()
  view.rerender(form(key))
  fireEvent.click(send())
  await screen.findByText(/Disconnected/)
  expect(screen.getByText('Sunset')).toBeVisible()
  fireEvent.click(send())
  await waitFor(() => expect(screen.queryByText('Sunset')).toBeNull())
  const calls = vi.mocked(sendMessage).mock.calls
  expect(calls).toHaveLength(2)
  expect(calls[0]![0]).toMatchObject({ content: '', gifId: '2026', attachmentIds: [] })
  expect(calls[1]![0].nonce).toEqual(calls[0]![0].nonce)
})
