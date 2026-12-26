import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { ServerView } from '../../lib/generated/ServerView'
import { invokeBridge } from '../../lib/tauri'
import { useVoiceStore } from '../voice/store'
import { MemberPicture } from './MemberPicture'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))

const photo = 'data:image/jpeg;base64,b25l'
const card = (avatar: string | null) => (
  <dialog open aria-label="Mina">
    <header>
      <MemberPicture server="night" user="mina" name="Mina" username="mina" avatar={avatar} />
      <button className="icon-button">Close card</button>
    </header>
  </dialog>
)
const open = () => screen.findByRole('button', { name: 'View Mina’s picture' })
const larger = () => screen.queryByRole('dialog', { name: 'Mina’s picture' })

afterEach(cleanup)
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  vi.mocked(invokeBridge).mockReset().mockResolvedValue(photo)
  useVoiceStore.setState({ views: { night: { ownUserId: 'me' } as ServerView } })
})

it('opens the picture larger and returns to it, without downloading it again', async () => {
  render(card('one'))
  fireEvent.click(await open())
  expect(larger()!.querySelector('img')).toHaveAttribute('src', photo)
  fireEvent.click(screen.getByRole('button', { name: 'Close picture' }))
  expect(larger()).toBeNull()
  await waitFor(async () => expect(await open()).toHaveFocus())
  fireEvent.click(await open())
  fireEvent(larger()!, new Event('cancel', { cancelable: true }))
  expect(larger()).toBeNull()
  expect(invokeBridge).toHaveBeenCalledTimes(1)
})

it('does not stretch a small picture as far as a large one', async () => {
  render(card('one'))
  fireEvent.click(await open())
  const image = larger()!.querySelector('img')!
  for (const [natural, shown] of [
    [128, '256px'],
    [300, '300px'],
    [512, '512px'],
  ] as const) {
    Object.defineProperty(image, 'naturalWidth', { value: natural, configurable: true })
    fireEvent.load(image)
    expect(image.style.maxWidth).toBe(shown)
  }
})

it('shows initials that cannot be opened without a picture', async () => {
  const { rerender } = render(card(null))
  expect(screen.getByText('M')).toBeVisible()
  expect(screen.getAllByRole('button')).toHaveLength(1)
  vi.mocked(invokeBridge).mockRejectedValue(new Error('offline'))
  rerender(card('one'))
  await waitFor(() => expect(invokeBridge).toHaveBeenCalled())
  expect(screen.getAllByRole('button')).toHaveLength(1)
})

it('closes when the picture is removed, and stays closed for the next one', async () => {
  const { rerender } = render(card('one'))
  fireEvent.click(await open())
  rerender(card(null))
  expect(larger()).toBeNull()
  expect(screen.getByText('M')).toBeVisible()
  await waitFor(() => expect(screen.getByRole('button', { name: 'Close card' })).toHaveFocus())
  vi.mocked(invokeBridge).mockResolvedValue('data:image/jpeg;base64,dHdv')
  rerender(card('two'))
  await open()
  expect(larger()).toBeNull()
})
