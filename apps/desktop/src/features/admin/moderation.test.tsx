import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { MemberManager } from './MemberManager'
import { invokeBridge } from '../../lib/tauri'
import type { ModerationPage } from '../../lib/generated/ModerationPage'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
const member = {
  id: 'member',
  username: 'guest',
  name: 'Guest',
  roles: ['Everyone'],
  joinedAt: '1700000000000',
  lastSessionAt: null,
  disabled: false,
  banned: false,
  canKick: true,
  canBan: true,
  canManageAccount: false,
  administrator: false,
}
const original: ModerationPage = {
  members: [
    member,
    { ...member, id: 'self', username: 'owner', name: 'Owner', canKick: false, canBan: false },
  ],
  bans: [],
  nextCursor: 'next',
  canBan: true,
}
let denied: boolean
let calls: unknown[]
beforeEach(() => {
  denied = false
  calls = []
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command, args) => {
      if (command === 'moderate_member') {
        calls.push(args)
        if (denied) throw new Error('Hierarchy denied')
        return
      }
      const options = args as { bans: boolean; before: string | null }
      return options.bans
        ? {
            ...original,
            members: [],
            bans: [
              {
                id: 'ban',
                userId: 'member',
                username: 'guest',
                name: 'Guest',
                roles: ['Everyone'],
                reason: '<script>unsafe</script>',
                createdAt: '1700000000000',
                expiresAt: null,
                bannedBy: 'owner',
                canUnban: true,
              },
            ],
            nextCursor: null,
          }
        : options.before
          ? { ...original, members: [], nextCursor: null }
          : structuredClone(original)
    })
})
afterEach(cleanup)
const props = {
  server: 'server',
  serverName: 'Night Shift',
  connected: true,
  permitted: true,
  openRoles: vi.fn(),
  close: vi.fn(),
}
const mount = () => render(<MemberManager {...props} />)
const choose = (name: string, action: string) => {
  fireEvent.click(screen.getByRole('button', { name: `Actions for ${name}` }))
  fireEvent.click(screen.getByRole('menuitem', { name: action }))
}
it('guards self/hierarchy and requires confirmation before a timed ban', async () => {
  mount()
  await screen.findByText('Guest')
  // Nothing can be done to oneself, so there is no menu.
  const owner = screen.getByText('Owner').closest('tr')!
  expect(within(owner).queryByRole('button')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Actions for Guest' }))
  expect(screen.getAllByRole('menuitem').map((item) => item.textContent)).toEqual(['Kick…', 'Ban…'])
  fireEvent.click(screen.getByRole('menuitem', { name: 'Ban…' }))
  expect(screen.getByRole('button', { name: 'Confirm action' })).toBeDisabled()
  fireEvent.change(screen.getByLabelText(/^Reason/), { target: { value: 'Repeated harassment' } })
  fireEvent.change(screen.getByLabelText('Ban duration'), { target: { value: '604800' } })
  fireEvent.change(screen.getByLabelText('Type guest to confirm'), { target: { value: 'guest' } })
  fireEvent.click(screen.getByRole('button', { name: 'Confirm action' }))
  await screen.findByText('guest was banned.')
  expect(calls).toEqual([
    {
      serverId: 'server',
      action: {
        kind: 'ban',
        userId: 'member',
        reason: 'Repeated harassment',
        durationSeconds: 604800,
      },
    },
  ])
})
it('preserves denied drafts and bounds Unicode reasons', async () => {
  mount()
  await screen.findByText('Guest')
  denied = true
  choose('Guest', 'Kick…')
  fireEvent.change(screen.getByLabelText(/^Reason/), { target: { value: '😀'.repeat(501) } })
  fireEvent.change(screen.getByLabelText('Type guest to confirm'), { target: { value: 'guest' } })
  expect(screen.getByRole('button', { name: 'Confirm action' })).toBeDisabled()
  fireEvent.change(screen.getByLabelText(/^Reason/), { target: { value: 'Reason retained' } })
  fireEvent.click(screen.getByRole('button', { name: 'Confirm action' }))
  await screen.findByText(/Hierarchy denied/)
  expect(screen.getByLabelText(/^Reason/)).toHaveValue('Reason retained')
  expect(screen.queryByText('guest was disconnected.')).not.toBeInTheDocument()
})
it('paginates search and resets the cursor when searching', async () => {
  mount()
  await screen.findByText('Guest')
  fireEvent.click(screen.getByRole('button', { name: 'Next page' }))
  await screen.findByText('No members match this search.')
  expect(invokeBridge).toHaveBeenCalledWith('get_moderation_page', {
    serverId: 'server',
    bans: false,
    before: 'next',
    query: '',
  })
  fireEvent.change(screen.getByLabelText('Search members'), { target: { value: 'Guest' } })
  fireEvent.click(screen.getByRole('button', { name: 'Search' }))
  await screen.findByText('Guest')
  expect(invokeBridge).toHaveBeenLastCalledWith('get_moderation_page', {
    serverId: 'server',
    bans: false,
    before: null,
    query: 'Guest',
  })
})
it('renders ban reasons as text and confirms unban by user identifier', async () => {
  mount()
  await screen.findByText('Guest')
  fireEvent.click(screen.getByRole('button', { name: 'Active bans' }))
  await screen.findByText('<script>unsafe</script>')
  expect(screen.getByText('Permanent')).toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Unban' }))
  fireEvent.change(screen.getByLabelText('Type guest to confirm'), { target: { value: 'guest' } })
  fireEvent.click(screen.getByRole('button', { name: 'Confirm action' }))
  await screen.findByText('Ban lifted for guest.')
  expect(calls).toEqual([
    {
      serverId: 'server',
      action: { kind: 'unban', userId: 'member', reason: '', durationSeconds: null },
    },
  ])
})
it('discards pending responses when the server or the permission changes', async () => {
  let resolve!: (value: ModerationPage) => void
  vi.mocked(invokeBridge).mockImplementation(
    () =>
      new Promise((r) => {
        resolve = r
      }),
  )
  const view = mount()
  view.rerender(<MemberManager {...props} server="other" permitted={false} />)
  resolve(original)
  await waitFor(() =>
    expect(screen.getByRole('alert')).toHaveTextContent('Connect with moderator permissions'),
  )
  expect(screen.queryByText('Guest')).not.toBeInTheDocument()
  expect(screen.queryByRole('button', { name: 'Actions for Guest' })).not.toBeInTheDocument()
})

const panel = (connected: boolean) => <MemberManager {...props} connected={connected} />
async function interruptedBan() {
  const read = vi.mocked(invokeBridge).getMockImplementation()!
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    if (command !== 'moderate_member') return read(command, args)
    calls.push(args)
    return new Promise(() => {})
  })
  const ui = render(panel(true))
  await screen.findByText('Guest')
  choose('Guest', 'Ban…')
  fireEvent.change(screen.getByLabelText('Type guest to confirm'), { target: { value: 'guest' } })
  fireEvent.click(screen.getByRole('button', { name: 'Confirm action' }))
  ui.rerender(panel(false))
  expect(screen.getByRole('alert')).toHaveTextContent('Your changes may have been saved.')
  // The list and the reason stay to read.
  expect(screen.getByText('Guest')).toBeInTheDocument()
  expect(screen.getByLabelText(/^Reason/)).toHaveAttribute('readonly')
  expect(screen.getByRole('button', { name: 'Cancel action' })).toBeDisabled()
  return ui
}
it('asks the server whether an interrupted ban was made, without repeating it', async () => {
  const ui = await interruptedBan()
  original.members[0]!.banned = true
  try {
    ui.rerender(panel(true))
    await screen.findByText('guest was banned.')
  } finally {
    original.members[0]!.banned = false
  }
  expect(calls).toHaveLength(1)
})
it('keeps the confirmation when an interrupted ban was not made', async () => {
  const ui = await interruptedBan()
  ui.rerender(panel(true))
  await screen.findByText('Couldn’t save.')
  expect(screen.getByRole('button', { name: 'Confirm action' })).toBeEnabled()
  expect(calls).toHaveLength(1)
})
it('can always leave an action after reconnecting, and reads again by itself', async () => {
  const ui = render(panel(true))
  await screen.findByText('Guest')
  choose('Guest', 'Ban…')
  fireEvent.change(screen.getByLabelText('Type guest to confirm'), { target: { value: 'guest' } })
  ui.rerender(panel(false))
  vi.useFakeTimers()
  try {
    vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'timeout', message: 'Timed out' })
    ui.rerender(panel(true))
    await act(async () => {})
    expect(screen.getByRole('button', { name: 'Confirm action' })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Cancel action' })).toBeEnabled()
    await act(async () => vi.advanceTimersByTime(5000))
    expect(screen.getByRole('button', { name: 'Confirm action' })).toBeEnabled()
    expect(screen.queryByRole('alert')).toBeNull()
  } finally {
    vi.useRealTimers()
  }
  fireEvent.click(screen.getByRole('button', { name: 'Cancel action' }))
  expect(screen.queryByLabelText('Type guest to confirm')).toBeNull()
  expect(calls).toHaveLength(0)
})
