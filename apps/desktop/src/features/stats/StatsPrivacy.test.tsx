import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { StatsSettings } from '../../lib/generated/StatsSettings'
import { invokeBridge } from '../../lib/tauri'
import { StatsPrivacy } from './StatsPrivacy'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => true }))
type Saved = StatsSettings & { name: string }
let alex: Saved
let saved: Record<string, Saved>
beforeEach(() => {
  // jsdom has no modal dialogs.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  alex = { name: 'Alex', recording: true, notice: false, empty: false, synced: false }
  saved = { alex }
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    const profile = saved[args?.profileId as string]
    if (command === 'local_profiles')
      return { profiles: Object.entries(saved).map(([id, { name }]) => ({ id, name })) }
    if (command === 'stats_settings') return { ...profile }
    if (command === 'set_stats_recording') Object.assign(profile!, { recording: args?.recording })
    if (command === 'delete_stats') Object.assign(profile!, { empty: true })
  })
})
afterEach(() => {
  cleanup()
  vi.mocked(invokeBridge).mockReset()
})
async function open() {
  render(<StatsPrivacy />)
  await act(async () => {})
}
const click = (name: string, root = screen as Pick<typeof screen, 'getByRole'>) =>
  act(async () => {
    fireEvent.click(root.getByRole('button', { name }))
  })

it('says where stats are kept', async () => {
  await open()
  expect(screen.getByText(/stay on this computer\. Servers/)).toBeVisible()
  await act(async () => {
    fireEvent.click(screen.getByRole('switch', { name: 'Record my stats' }))
  })
  expect(screen.getByRole('switch')).not.toBeChecked()
  expect(screen.getByText(/Recording is off/)).toBeVisible()
  cleanup()
  alex.synced = true
  await open()
  expect(screen.getByText(/encrypted, on your sync servers/)).toBeVisible()
})

it('says what deleting reaches', async () => {
  alex.synced = true
  await open()
  await click('Delete my stats')
  const dialog = screen.getByRole('dialog', { name: 'Delete your stats?' })
  expect(dialog).toHaveAccessibleDescription(/Your other computers and sync servers delete theirs/)
  expect(dialog).toHaveAccessibleDescription(/Backups you’ve saved keep their copy/)
  await click('Delete my stats', within(dialog))
  expect(screen.queryByRole('dialog')).toBeNull()
  expect(screen.getByText('Nothing has been recorded yet.')).toBeVisible()
  await click('Delete my stats')
  expect(screen.queryByRole('dialog')).toBeNull()
})

it('keeps the switch as it was when saving fails', async () => {
  await open()
  const answer = vi.mocked(invokeBridge).getMockImplementation()!
  vi.mocked(invokeBridge).mockImplementation((command, args) =>
    command === 'set_stats_recording'
      ? Promise.reject({ code: 'stats', message: 'Disk full' })
      : answer(command, args),
  )
  await act(async () => {
    fireEvent.click(screen.getByRole('switch'))
  })
  expect(screen.getByRole('switch')).toBeChecked()
  expect(screen.getByRole('alert')).toHaveTextContent('Disk full')
})

it('keeps profiles apart', async () => {
  saved.studio = { name: 'Studio', recording: false, notice: false, empty: true, synced: false }
  await open()
  expect(screen.getByRole('switch', { name: 'Record stats for Alex' })).toBeChecked()
  expect(screen.getByRole('switch', { name: 'Record stats for Studio' })).not.toBeChecked()
  await click('Delete stats for Studio')
  expect(screen.queryByRole('dialog')).toBeNull()
  await click('Delete stats for Alex')
  expect(screen.getByRole('dialog', { name: 'Delete Alex’s stats?' })).toBeVisible()
})
