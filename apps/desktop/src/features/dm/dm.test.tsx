import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { DmDialog } from './DmDialog'
import { DmList } from './DmList'
import { MemberAccess } from '../channels/memberAccess'
import { useStreams } from '../stream/store'
import { DmHeader } from './DmHeader'
import {
  dmBot,
  dmName,
  dmDetail,
  matchesDm,
  sortedDms,
  canAddMembers,
  dmOnline,
  unreadBadge,
  unreadLabel,
} from './model'
import { MemberMenu } from '../channels/MemberMenu'
import { dmAction, openDm } from './api'
import { refreshVoice, useVoiceStore } from '../voice/store'
import type { ServerView } from '../../lib/generated/ServerView'
import type { MemberView } from '../../lib/generated/MemberView'
import type { DmView } from '../../lib/generated/DmView'
vi.mock('./api', async (original) => ({
  ...(await original<typeof import('./api')>()),
  dmAction: vi.fn(),
}))
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../voice/store', async (original) => ({
  ...(await original<typeof import('../voice/store')>()),
  refreshVoice: vi.fn(),
}))
import { invokeBridge } from '../../lib/tauri'

const member = (id: string): MemberView => ({
  id,
  displayName: 'Same display name',
  username: id,
  otherRoles: [],
  roleName: 'Member',
  roleColor: null,
  rolePosition: 0,
  presence: 'online',
  activity: '',
  canKick: false,
  canBan: false,
  canTimeout: false,
  canMute: false,
  canMove: false,
  volume: 100,
  localMuted: false,
  bot: false,
  deleted: false,
})
const conversation: DmView = {
  id: 'group',
  name: 'Raid',
  kind: 5,
  memberIds: ['own', 'alice', 'bob'],
  creatorId: 'own',
  lastActivity: 100,
  unread: true,
  mentions: 2,
  unreadCount: null,
}
const view: ServerView = {
  ownUserId: 'own',
  canModerateMembers: false,
  canManageServer: false,
  canManageRoles: false,
  canManageChannels: false,
  canManageWebhooks: false,
  canViewAuditLog: false,
  canCreateInvites: false,
  canManageInvites: false,
  channels: [],
  directMessages: [conversation],
  moreDirectMessages: false,
  members: ['own', 'alice', 'bob', 'carol'].map(member),
  participants: [],
  activeVoice: null,
}
beforeEach(() => {
  vi.clearAllMocks()
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '')
  }
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open')
  }
})
afterEach(cleanup)
it('keeps existing DMs accessible while a timeout prevents starting or expanding one', () => {
  const select = vi.fn()
  render(
    <>
      <DmList
        server="s"
        view={view}
        selected="group"
        connected
        canCreate={false}
        select={select}
        create={vi.fn()}
      />
      <DmHeader
        server="s"
        onMenu={vi.fn()}
        conversation={conversation}
        view={view}
        connected
        canInvite={false}
        manage={vi.fn()}
      />
    </>,
  )
  expect(screen.getByRole('button', { name: 'New direct message' })).toBeDisabled()
  expect(screen.getByRole('button', { name: 'Add members' })).toBeDisabled()
  expect(screen.getByRole('button', { name: 'Leave group' })).toBeEnabled()
  fireEvent.click(screen.getByRole('button', { name: 'Open group message Raid' }))
  expect(select).toHaveBeenCalledWith('group')
})
it('sorts by last activity, resolves participant labels and keeps presence/unread accessible', () => {
  const pair = {
    ...conversation,
    id: 'pair',
    kind: 4,
    memberIds: ['own', 'alice'],
    lastActivity: 200,
    name: '',
  }
  expect(sortedDms([conversation, pair]).map((dm) => dm.id)).toEqual(['pair', 'group'])
  const members = new Map(view.members.map((m) => [m.id, m]))
  expect(dmName(pair, members, 'own')).toBe('Same display name')
  expect(dmOnline(pair, members, 'own')).toBe(true)
  expect(dmName(conversation, members, 'own')).toBe('Raid')
  const select = vi.fn()
  render(
    <DmList
      server="s"
      view={{ ...view, directMessages: [conversation, pair] }}
      selected="pair"
      connected
      select={select}
      create={vi.fn()}
    />,
  )
  expect(screen.getAllByRole('button', { name: /^Open/ })[0]).toHaveAttribute(
    'aria-current',
    'page',
  )
  fireEvent.click(screen.getByRole('button', { name: 'Open group message Raid' }))
  expect(select).toHaveBeenCalledWith('group')
  expect(screen.getAllByLabelText('2 mentions')).toHaveLength(2)
  expect(screen.getAllByLabelText('Participant online')).toHaveLength(2)
})
it('shows each counted conversation’s unread messages, capped at 99+, and keeps the dot otherwise', () => {
  expect([0, 1, 99, 100, 1500].map(unreadBadge)).toEqual(['0', '1', '99', '99+', '99+'])
  expect(unreadLabel(1)).toBe('1 unread message')
  const dm = (id: string, unreadCount: number | null, unread = true): DmView => ({
    ...conversation,
    id,
    kind: 4,
    memberIds: ['own', id],
    mentions: 0,
    unread,
    unreadCount,
  })
  render(
    <DmList
      server="s"
      view={{
        ...view,
        members: ['own', 'alice', 'bob', 'carol', 'dave', 'erin'].map((id) => ({
          ...member(id),
          displayName: id,
        })),
        directMessages: [
          dm('alice', 3),
          dm('bob', 1),
          dm('carol', 150),
          // Only the user's own messages are newer than the cursor.
          dm('dave', 0),
          // A server without `dm-unread-counts`.
          dm('erin', null),
        ],
      }}
      selected={undefined}
      connected
      select={vi.fn()}
      create={vi.fn()}
    />,
  )
  const badge = (label: string) => screen.getByLabelText(label)
  expect(badge('3 unread messages')).toHaveTextContent('3')
  expect(badge('1 unread message')).toHaveTextContent('1')
  expect(badge('150 unread messages')).toHaveTextContent('99+')
  expect(
    screen.getByRole('button', { name: 'Open direct message alice, 3 unread messages' }),
  ).toBeInTheDocument()
  expect(
    screen.getByRole('button', { name: 'Open direct message carol, 150 unread messages' }),
  ).toBeInTheDocument()
  const dave = screen.getByRole('button', { name: 'Open direct message dave' })
  expect(dave.querySelector('.unread-count, .unread-marker')).toBeNull()
  const erin = screen.getByRole('button', { name: 'Open direct message erin' })
  expect(erin.querySelector('.unread-count')).toBeNull()
  expect(screen.getAllByLabelText('Unread messages')).toHaveLength(1)
})
it('requires two other people for groups and sends immutable IDs plus the name', async () => {
  vi.mocked(dmAction).mockResolvedValue({ channelId: 'created', warning: null })
  const complete = vi.fn()
  render(
    <DmDialog
      server="server-a"
      view={view}
      mode="create"
      connected
      close={vi.fn()}
      complete={complete}
    />,
  )
  fireEvent.click(screen.getByRole('checkbox', { name: 'Group conversation' }))
  fireEvent.change(screen.getByLabelText('Group name (optional)'), {
    target: { value: 'Game night' },
  })
  fireEvent.click(screen.getByRole('checkbox', { name: /@alice/ }))
  expect(screen.getByRole('button', { name: 'Open conversation' })).toBeDisabled()
  fireEvent.click(screen.getByRole('checkbox', { name: /@bob/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Open conversation' }))
  await waitFor(() =>
    expect(complete).toHaveBeenCalledWith({ channelId: 'created', warning: null }),
  )
  expect(dmAction).toHaveBeenCalledWith('server-a', {
    kind: 'create',
    userIds: ['alice', 'bob'],
    name: 'Game night',
  })
})
it('does not offer a deleted account as someone to message', () => {
  const withDeleted = {
    ...view,
    members: [...view.members, { ...member('deleted-01'), deleted: true }],
  }
  render(
    <DmDialog
      server="s"
      view={withDeleted}
      mode="create"
      connected
      close={vi.fn()}
      complete={vi.fn()}
    />,
  )
  expect(screen.getByRole('checkbox', { name: /@alice/ })).toBeVisible()
  expect(screen.queryByRole('checkbox', { name: /deleted-01/ })).toBeNull()
})
it('retains selection on a server denial and does not claim a conversation opened', async () => {
  vi.mocked(dmAction).mockRejectedValue({ message: 'That user is unavailable.' })
  const complete = vi.fn()
  render(
    <DmDialog server="s" view={view} mode="create" connected close={vi.fn()} complete={complete} />,
  )
  fireEvent.click(screen.getByRole('checkbox', { name: /@alice/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Open conversation' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('unavailable')
  expect(screen.getByRole('checkbox', { name: /@alice/ })).toBeChecked()
  expect(complete).not.toHaveBeenCalled()
})
it('limits adds to nonmembers and gates creator controls and disconnected changes', () => {
  expect(canAddMembers(conversation, 'alice')).toBe(false)
  expect(canAddMembers({ ...conversation, memberIds: Array(10).fill('own') }, 'own')).toBe(false)
  const { unmount } = render(
    <DmHeader
      server="s"
      onMenu={vi.fn()}
      conversation={conversation}
      view={{ ...view, ownUserId: 'alice' }}
      connected
      manage={vi.fn()}
    />,
  )
  expect(screen.getByRole('button', { name: 'Add members' })).toBeDisabled()
  expect(screen.getByRole('button', { name: 'Leave group' })).toBeEnabled()
  unmount()
  render(
    <DmDialog
      server="s"
      view={view}
      conversation={conversation}
      mode="add"
      connected={false}
      close={vi.fn()}
      complete={vi.fn()}
    />,
  )
  expect(screen.queryByRole('checkbox', { name: /@alice/ })).not.toBeInTheDocument()
  expect(screen.getByRole('checkbox', { name: /@carol/ })).toBeInTheDocument()
  expect(screen.getByRole('button', { name: 'Add members' })).toBeDisabled()
})
it('passes a naming warning to the workspace without retrying creation', async () => {
  const result = { channelId: 'created', warning: 'Created, but naming failed' }
  vi.mocked(dmAction).mockResolvedValue(result)
  const complete = vi.fn()
  render(
    <DmDialog server="s" view={view} mode="create" connected close={vi.fn()} complete={complete} />,
  )
  fireEvent.click(screen.getByRole('checkbox', { name: /@alice/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Open conversation' }))
  await waitFor(() => expect(complete).toHaveBeenCalledWith(result))
  expect(dmAction).toHaveBeenCalledOnce()
})
it('opening a partner selects the returned existing DM only on its own server', async () => {
  vi.mocked(invokeBridge).mockResolvedValue({ channelId: 'existing', warning: null })
  useVoiceStore.setState({ selected: { other: 'keep-this' } })
  await openDm('server-a', 'alice')
  expect(invokeBridge).toHaveBeenCalledWith('dm_action', {
    serverId: 'server-a',
    action: { kind: 'create', userIds: ['alice'], name: '' },
  })
  expect(refreshVoice).toHaveBeenCalledWith('server-a')
  expect(useVoiceStore.getState().selected).toEqual({ other: 'keep-this', 'server-a': 'existing' })
})
it('loads the next page of conversations when the end of the list scrolls into view', async () => {
  const observed: { callback: IntersectionObserverCallback; target?: Element }[] = []
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      entry: { callback: IntersectionObserverCallback; target?: Element }
      constructor(callback: IntersectionObserverCallback) {
        this.entry = { callback }
        observed.push(this.entry)
      }
      observe(target: Element) {
        this.entry.target = target
      }
      disconnect() {
        this.entry.target = undefined
      }
    },
  )
  const reach = () =>
    observed
      .filter((o) => o.target)
      .forEach((o) =>
        o.callback(
          [{ isIntersecting: true, target: o.target! } as IntersectionObserverEntry],
          {} as IntersectionObserver,
        ),
      )
  vi.mocked(invokeBridge).mockResolvedValue(false)
  const older: DmView = { ...conversation, id: 'older', name: 'Older raid', lastActivity: 1 }
  const props = { selected: undefined, connected: true, select: vi.fn(), create: vi.fn() }
  const { rerender } = render(
    <DmList server="server-a" view={{ ...view, moreDirectMessages: true }} {...props} />,
  )
  expect(screen.queryByRole('button', { name: 'Open group message Older raid' })).toBeNull()
  reach()
  reach()
  await waitFor(() => expect(refreshVoice).toHaveBeenCalledWith('server-a'))
  expect(invokeBridge).toHaveBeenCalledOnce()
  expect(invokeBridge).toHaveBeenCalledWith('load_dms', { serverId: 'server-a' })
  rerender(
    <DmList
      server="server-a"
      view={{ ...view, directMessages: [conversation, older], moreDirectMessages: false }}
      {...props}
    />,
  )
  expect(screen.getByRole('button', { name: 'Open group message Older raid' })).toBeInTheDocument()
  expect(screen.queryByRole('button', { name: 'Load older conversations' })).toBeNull()
  // Browsing the inbox must not open a thread and advance its read cursor.
  expect(props.select).not.toHaveBeenCalled()
  expect(screen.getAllByLabelText('Unread messages')).toHaveLength(2)
  reach()
  expect(invokeBridge).toHaveBeenCalledOnce()
  vi.unstubAllGlobals()
})

it('keeps the roster quick menu scoped to existing DMs and the connected voice room', () => {
  const pair = { ...conversation, id: 'pair', kind: 4, memberIds: ['own', 'alice'] }
  const current = { ...view, directMessages: [conversation, pair] }
  useVoiceStore.setState({
    views: { s: current },
    active: { serverId: 's', channelId: 'room', ready: true, muted: false, deafened: false },
  })
  useStreams.setState({
    views: {
      s: {
        canShare: true,
        share: null,
        watching: [],
        tracks: [
          { user: 'alice', channel: 'room', track: 7 },
          { user: 'bob', channel: 'other', track: 8 },
        ],
      },
    },
  })
  const profile = vi.fn()
  const { unmount } = render(
    <MemberAccess value="existing">
      <DmHeader
        server="s"
        conversation={conversation}
        view={current}
        connected
        onMenu={profile}
        manage={vi.fn()}
      />
    </MemberAccess>,
  )
  try {
    fireEvent.click(screen.getByRole('button', { name: /@alice/ }))
    expect(screen.getByRole('menuitem', { name: /Message Same display name/ })).toBeEnabled()
    expect(screen.getByRole('menuitem', { name: 'Watch screen' })).toBeEnabled()
    fireEvent.keyDown(screen.getByRole('menu'), { key: 'Escape' })
    fireEvent.click(screen.getByRole('button', { name: /@bob/ }))
    expect(screen.getByRole('menuitem', { name: /Message Same display name/ })).toBeDisabled()
    expect(screen.queryByRole('menuitem', { name: 'Watch screen' })).toBeNull()
    fireEvent.click(screen.getByRole('menuitem', { name: 'View profile' }))
    expect(profile).toHaveBeenCalledWith('bob')
  } finally {
    unmount()
    useVoiceStore.setState({ views: {}, active: null })
    useStreams.setState({ views: {} })
  }
})

it('searches older conversations and matches group participants without opening a thread', async () => {
  const props = {
    selected: undefined,
    connected: true,
    select: vi.fn(),
    create: vi.fn(),
    server: 'server-a',
  }
  vi.mocked(invokeBridge).mockResolvedValue(false)
  const { rerender } = render(<DmList {...props} view={{ ...view, moreDirectMessages: true }} />)
  fireEvent.change(screen.getByRole('searchbox'), { target: { value: '@charlie' } })
  await waitFor(() => expect(refreshVoice).toHaveBeenCalledWith('server-a'))
  const older = {
    ...conversation,
    id: 'old',
    name: 'Earlier conversation',
    memberIds: ['own', 'alice', 'charlie'],
  }
  rerender(
    <DmList
      {...props}
      view={{
        ...view,
        members: [...view.members, member('charlie')],
        directMessages: [conversation, older],
      }}
    />,
  )
  expect(
    screen.getByRole('button', { name: 'Open group message Earlier conversation' }),
  ).toBeVisible()
  expect(screen.queryByRole('button', { name: 'Open group message Raid' })).toBeNull()
  expect(props.select).not.toHaveBeenCalled()
})

it('finds the bot in a direct message, and not in a group', () => {
  const members = new Map(
    [member('own'), { ...member('alice'), bot: true }, member('bob')].map((m) => [m.id, m]),
  )
  const pair = { ...conversation, kind: 4, memberIds: ['own', 'alice'] }
  expect(dmBot(pair, members, 'own')?.id).toBe('alice')
  expect(dmBot({ ...pair, memberIds: ['own', 'bob'] }, members, 'own')).toBeUndefined()
  expect(dmBot(conversation, members, 'own')).toBeUndefined()
})
const named = ['own', 'alice'].map((id) => ({ ...member(id), displayName: id.toUpperCase() }))
const pair: DmView = { ...conversation, id: 'pair', kind: 4, name: '', memberIds: ['own', 'alice'] }
const notes: DmView = { ...pair, id: 'notes', memberIds: ['own'], unread: false, mentions: 0 }

it('names your own conversation after you and finds it by your name or “you”', () => {
  const members = new Map(named.map((m) => [m.id, m]))
  expect(dmName(notes, members, 'own')).toBe('OWN (you)')
  expect(dmDetail(notes, members, 'own')).toBe('@own')
  expect(dmOnline(notes, members, 'own')).toBe(true)
  // A group everyone else has left is still a group.
  const alone = { ...conversation, name: '', memberIds: ['own'] }
  expect(dmName(alone, members, 'own')).toBe('Group conversation')
  const found = (query: string) =>
    [notes, pair, conversation]
      .filter((dm) => matchesDm(dm, members, 'own', query))
      .map((d) => d.id)
  // You are in all three, so your name must not match the other two.
  expect(found('own')).toEqual(['notes'])
  expect(found('(you)')).toEqual(['notes'])
  expect(found('alice')).toEqual(['pair', 'group'])
  render(
    <DmList
      server="s"
      view={{ ...view, members: named, directMessages: [pair, notes] }}
      selected="notes"
      connected
      select={vi.fn()}
      create={vi.fn()}
    />,
  )
  const row = screen.getByRole('button', { name: 'Open direct message OWN (you)' })
  expect(row).toHaveAttribute('aria-current', 'page')
  expect(row.querySelector('.dm-group')).toBeNull()
})
it('lists you last for a new conversation, but not for a group', async () => {
  vi.mocked(dmAction).mockResolvedValue({ channelId: 'notes', warning: null })
  const complete = vi.fn()
  render(
    <DmDialog
      server="s"
      view={{ ...view, members: named }}
      mode="create"
      connected
      close={vi.fn()}
      complete={complete}
    />,
  )
  const people = () =>
    screen.getAllByRole('checkbox', { name: /@/ }).map((box) => box.closest('label')?.textContent)
  expect(people()).toEqual(['ALICE @alice', 'OWN (you) @own'])
  fireEvent.click(screen.getByRole('checkbox', { name: 'Group conversation' }))
  expect(people()).toEqual(['ALICE @alice'])
  fireEvent.click(screen.getByRole('checkbox', { name: 'Group conversation' }))
  fireEvent.change(screen.getByLabelText('Find members'), { target: { value: 'you' } })
  expect(people()).toEqual(['OWN (you) @own'])
  fireEvent.click(screen.getByRole('checkbox', { name: /@own/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Open conversation' }))
  await waitFor(() => expect(complete).toHaveBeenCalled())
  expect(dmAction).toHaveBeenCalledWith('s', { kind: 'create', userIds: ['own'], name: '' })
})
it('messages yourself from your profile, and only reopens it during a timeout', async () => {
  vi.mocked(invokeBridge).mockResolvedValue({ channelId: 'notes', warning: null })
  const close = vi.fn()
  const menu = (directMessages: DmView[], timedOut: boolean) => (
    <MemberMenu
      server="s"
      serverName="Night Shift"
      member={named[0]!}
      view={{ ...view, members: named, directMessages }}
      close={close}
      connected
      timedOut={timedOut}
    />
  )
  const { rerender } = render(menu([pair], true))
  const message = () => screen.getByRole('button', { name: 'Message yourself' })
  expect(message()).toBeDisabled()
  rerender(menu([pair, notes], true))
  expect(message()).toBeEnabled()
  rerender(menu([], false))
  fireEvent.click(message())
  await waitFor(() => expect(close).toHaveBeenCalled())
  expect(invokeBridge).toHaveBeenCalledWith('dm_action', {
    serverId: 's',
    action: { kind: 'create', userIds: ['own'], name: '' },
  })
})
