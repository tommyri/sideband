import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { MemberManager } from './MemberManager'
import { invokeBridge } from '../../lib/tauri'
import type { ModerationDevice } from '../../lib/generated/ModerationDevice'
import type { ModerationMember } from '../../lib/generated/ModerationMember'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))

const mika: ModerationMember = {
  id: 'mika',
  username: 'mika',
  name: 'Mika',
  roles: ['Everyone'],
  joinedAt: '1700000000000',
  lastSessionAt: null,
  disabled: false,
  banned: false,
  canKick: true,
  canBan: true,
  canManageAccount: true,
  administrator: false,
}
const laptop: ModerationDevice = {
  id: 'laptop',
  addedAt: String(new Date(new Date().getFullYear(), 0, 1, 12).getTime()),
  lastUsedAt: null,
  connected: false,
}
const desktop: ModerationDevice = { ...laptop, id: 'desktop', connected: true }
let members: ModerationMember[]
let devices: ModerationDevice[]
let changes: { command: string; args: unknown }[]
/** What a change does before it answers. Rejecting is the server's refusal. */
let answer: () => Promise<void>
const openRoles = vi.fn()

beforeEach(() => {
  members = [mika]
  devices = [laptop, desktop]
  changes = []
  answer = async () => {}
  openRoles.mockReset()
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command, args) => {
      if (command === 'get_moderation_page')
        return { members: [...members], bans: [], nextCursor: null, canBan: true }
      if (command === 'get_member_devices') return [...devices]
      changes.push({ command, args })
      await answer()
      const { deviceId } = args as { deviceId?: string }
      if (deviceId) devices = devices.filter(({ id }) => id !== deviceId)
      else members = []
    })
})
afterEach(cleanup)

const panel = (connected = true) => (
  <MemberManager
    server="server"
    serverName="Night Shift"
    connected={connected}
    permitted
    openRoles={openRoles}
    close={vi.fn()}
  />
)
async function choose(action: string) {
  fireEvent.click(await screen.findByRole('button', { name: 'Actions for Mika' }))
  fireEvent.click(screen.getByRole('menuitem', { name: action }))
}
const inDialog = (name: string) => within(screen.getByRole('dialog', { name }))
const removal = 'Remove this device from Mika’s account?'
const deletion = 'Delete Mika’s account?'
async function openRemoval() {
  await choose('Devices…')
  fireEvent.click((await screen.findAllByRole('button', { name: /^Remove device/ }))[0]!)
}
async function confirmDeletion() {
  await choose('Delete account…')
  const dialog = inDialog(deletion)
  expect(dialog.getByRole('button', { name: 'Delete account' })).toBeDisabled()
  fireEvent.change(dialog.getByLabelText('Type mika to confirm'), { target: { value: 'mika' } })
  fireEvent.click(dialog.getByRole('button', { name: 'Delete account' }))
}

it('removes the chosen device after asking', async () => {
  render(panel())
  await choose('Devices…')
  const rows = await screen.findAllByRole('listitem')
  expect(rows[0]).toHaveTextContent('Not signed in')
  expect(rows[1]).toHaveTextContent('Connected now')
  fireEvent.click(within(rows[0]!).getByRole('button'))
  expect(screen.getByRole('dialog', { name: removal })).toHaveTextContent(
    'Mika’s other device stays signed in.',
  )
  expect(changes).toHaveLength(0)
  fireEvent.click(inDialog(removal).getByRole('button', { name: 'Remove device' }))
  expect(await screen.findByText('Device removed.')).toBeVisible()
  expect(changes).toEqual([
    {
      command: 'remove_member_device',
      args: { serverId: 'server', userId: 'mika', deviceId: 'laptop' },
    },
  ])
  expect(screen.getAllByRole('listitem')).toHaveLength(1)
  expect(screen.getByRole('heading', { name: 'Mika’s devices' })).toHaveFocus()
  fireEvent.click(screen.getByRole('button', { name: 'Back to members' }))
  expect(screen.getByRole('button', { name: 'Actions for Mika' })).toHaveFocus()
})

it('never removes the only device, and offers to delete the account', async () => {
  devices = [desktop]
  render(panel())
  await openRemoval()
  const only = inDialog('This is Mika’s only device')
  expect(only.queryByRole('button', { name: 'Remove device' })).toBeNull()
  fireEvent.click(only.getByRole('button', { name: 'Delete account…' }))
  expect(screen.getByRole('dialog', { name: deletion })).toBeVisible()
  expect(changes).toHaveLength(0)
})

it('deletes an account once its username is typed', async () => {
  render(panel())
  await confirmDeletion()
  expect(await screen.findByText('Mika’s account was deleted.')).toHaveFocus()
  expect(changes).toEqual([
    { command: 'delete_member', args: { serverId: 'server', userId: 'mika' } },
  ])
  await screen.findByText('No members match this search.')
})

it('warns that deleting a banned member’s account ends the ban', async () => {
  members = [{ ...mika, banned: true }]
  render(panel())
  await choose('Delete account…')
  expect(screen.getByRole('dialog', { name: deletion })).toHaveTextContent(
    'Deleting the account also ends the ban',
  )
})

it('sends you to the roles before an administrator’s account can be deleted', async () => {
  members = [{ ...mika, administrator: true }]
  render(panel())
  await choose('Delete account…')
  const dialog = inDialog('Mika is an administrator')
  expect(dialog.queryByRole('textbox')).toBeNull()
  fireEvent.click(dialog.getByRole('button', { name: 'Open roles' }))
  expect(openRoles).toHaveBeenCalledOnce()
  expect(screen.queryByRole('dialog', { name: 'Mika is an administrator' })).toBeNull()
})

it('says why the server refused, and keeps the dialog', async () => {
  answer = () => Promise.reject({ code: 'forbidden', message: 'Administrators only' })
  render(panel())
  await confirmDeletion()
  expect(await inDialog(deletion).findByRole('alert')).toHaveTextContent('Administrators only')
  expect(inDialog(deletion).getByRole('button', { name: 'Delete account' })).toBeEnabled()
})

it.each([true, false])(
  'asks what became of a deletion whose answer was lost (made: %s)',
  async (made) => {
    answer = () => new Promise(() => {})
    const ui = render(panel())
    await confirmDeletion()
    ui.rerender(panel(false))
    expect(inDialog(deletion).getByRole('alert')).toHaveTextContent('may have been done')
    if (made) members = []
    ui.rerender(panel(true))
    if (made) expect(await screen.findByText('Mika’s account was deleted.')).toBeVisible()
    else
      await waitFor(() =>
        expect(inDialog(deletion).getByRole('alert')).toHaveTextContent('Try again.'),
      )
    expect(changes).toHaveLength(1)
  },
)

it('notices a device that connects while the list is open', async () => {
  devices = [laptop, { ...desktop, connected: false }]
  render(panel())
  await screen.findByText('Mika')
  vi.useFakeTimers()
  try {
    fireEvent.click(screen.getByRole('button', { name: 'Actions for Mika' }))
    fireEvent.click(screen.getByRole('menuitem', { name: 'Devices…' }))
    await act(async () => {})
    expect(screen.queryByText('Connected now')).toBeNull()
    devices = [laptop, desktop]
    await act(async () => vi.advanceTimersByTime(10_000))
    expect(screen.getByText('Connected now')).toBeVisible()
  } finally {
    vi.useRealTimers()
  }
})
