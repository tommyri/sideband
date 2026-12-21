import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { invokeBridge } from '../../lib/tauri'
import { ProfileEditor } from './ProfileEditor'
import { useProfileEdits } from './useProfileEdits'
import { MemberPhoto } from './MemberPhoto'
import { useVoiceStore } from '../voice/store'
import type { ServerView } from '../../lib/generated/ServerView'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => false }))
afterEach(() => {
  cleanup()
  vi.resetAllMocks()
  useVoiceStore.setState({ views: {} })
})

const photo = 'data:image/jpeg;base64,b2xk'
const legacy = { name: 'Alex', photo, editorRevision: 'v1', photoRevision: null }
const privatePhoto = { ...legacy, editorRevision: 'v2', photoRevision: 0 }
const button = (name: string) => screen.getByRole('button', { name })

function Edit() {
  return <ProfileEditor name="Alex" edits={useProfileEdits()} />
}

it('opening once and later changing only the name never publishes an existing private photo', async () => {
  const invoke = vi.mocked(invokeBridge)
  invoke.mockResolvedValueOnce(legacy).mockResolvedValueOnce(privatePhoto)
  const { unmount } = render(<Edit />)
  expect(await screen.findByText('Share your existing photo?')).toBeVisible()
  expect(invoke).toHaveBeenLastCalledWith(
    'edit_local_profile',
    expect.objectContaining({ photoAction: 'keepPrivate', editorRevision: 'v1' }),
  )
  unmount()
  invoke
    .mockResolvedValueOnce(privatePhoto)
    .mockResolvedValueOnce({ ...privatePhoto, name: 'Taylor' })
  render(<Edit />)
  fireEvent.change(await screen.findByLabelText('Profile name'), { target: { value: 'Taylor' } })
  fireEvent.click(button('Save profile'))
  expect(await screen.findByText('Profile saved.')).toBeVisible()
  expect(invoke).toHaveBeenLastCalledWith(
    'edit_local_profile',
    expect.objectContaining({ photoAction: undefined, photo, name: 'Taylor' }),
  )
  fireEvent.click(button('Share photo…'))
  expect(screen.getByText('Who can see your photo?')).toBeVisible()
  fireEvent.click(button('Cancel'))
  expect(screen.getByText('Your photo stays private')).toBeVisible()
  expect(invoke).toHaveBeenCalledTimes(4)
})

it('requires an explicit choice and retries only the saved version', async () => {
  const invoke = vi.mocked(invokeBridge)
  invoke
    .mockResolvedValueOnce(legacy)
    .mockResolvedValueOnce(privatePhoto)
    .mockResolvedValueOnce({
      ...legacy,
      editorRevision: 'v3',
      photoRevision: 11,
      delivery: [
        { name: 'Night Shift', status: 'failed' },
        { name: 'Friday Games', status: 'offline' },
      ],
    })
    .mockResolvedValueOnce([{ name: 'Night Shift', status: 'updated' }])
  render(<Edit />)
  fireEvent.click(await screen.findByText('Use everywhere'))
  expect(await screen.findByText('Night Shift couldn’t update')).toBeVisible()
  expect(screen.getByText('Friday Games · Offline')).toBeVisible()
  expect(invoke).toHaveBeenLastCalledWith(
    'edit_local_profile',
    expect.objectContaining({ photoAction: 'publish', photo, editorRevision: 'v2' }),
  )
  fireEvent.click(button('Try again'))
  expect(await screen.findByText('Night Shift updated')).toBeVisible()
  expect(invoke).toHaveBeenLastCalledWith('retry_profile_photo', {
    profileId: 'primary',
    editorRevision: 'v3',
  })
})

it('discards stale member photo responses, shares active loads and isolates accounts', async () => {
  const invoke = vi.mocked(invokeBridge)
  let resolve!: (source: string) => void
  const first = new Promise<string>((accept) => {
    resolve = accept
  })
  invoke
    .mockReturnValueOnce(first)
    .mockResolvedValueOnce(photo)
    .mockRejectedValueOnce(new Error('offline'))
  const view = (ownUserId: string) => ({ ownUserId }) as ServerView
  useVoiceStore.setState({ views: { night: view('one') } })
  const pictures = (id: string | null) => (
    <>
      {[1, 2].map((n) => (
        <MemberPhoto key={n} server="night" user="alex" avatar={id}>
          A
        </MemberPhoto>
      ))}
    </>
  )
  const { rerender, container } = render(pictures('old'))
  await waitFor(() => expect(invoke).toHaveBeenCalledTimes(1))
  rerender(pictures('new'))
  await waitFor(() => expect(container.querySelectorAll('img')).toHaveLength(2))
  resolve('stale')
  expect(container.querySelector('img')).toHaveAttribute('src', photo)
  useVoiceStore.setState({ views: { night: view('two') } })
  await waitFor(() => expect(invoke).toHaveBeenCalledTimes(3))
  expect(container.textContent).toBe('AA')
  rerender(pictures(null))
  expect(container.querySelector('img')).toBeNull()
})
