import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { AppEvent } from '../../lib/bindings'
import type { ChannelView } from '../../lib/generated/ChannelView'
import type { FollowedTopicView } from '../../lib/generated/FollowedTopicView'
import { invokeBridge } from '../../lib/tauri'
import { useAppStore } from '../../store/app-store'
import { receiveChatEvent } from '../chat/api'
import { saveNotificationPreferences } from '../notifications/api'
import { defaults, type Preferences } from '../notifications/model'
import { useSettings } from '../settings/navigation'
import { FollowedTopics } from './FollowedTopics'
import { useFollowed } from './follows'
import { TopicStrip } from './TopicStrip'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => false }))

const ferry: FollowedTopicView = {
  id: 'ferry',
  name: 'The Last Ferry',
  channelId: 'general',
  sender: 'Jellyfin',
}
const notes: FollowedTopicView = {
  id: 'notes',
  name: 'Release notes',
  channelId: 'gone',
  sender: 'Home server',
}
// Every test is another account, because what is followed outlives a component.
let own = 0
let server: FollowedTopicView[]
let answer: (args: { topicId: string; followed: boolean }) => Promise<void>
let list: () => Promise<FollowedTopicView[]>
beforeEach(async () => {
  own += 1
  server = []
  list = async () => server
  answer = async ({ topicId, followed }) => {
    server = followed ? [...server, ferry] : server.filter(({ id }) => id !== topicId)
  }
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    if (command === 'followed_topics') return list()
    if (command === 'follow_topic') return answer(args as never)
    return undefined
  })
  useAppStore.setState({ servers: [{ id: 's', label: 'Night Shift' }] as never })
  await saveNotificationPreferences(defaults)
  vi.mocked(invokeBridge).mockClear()
})
afterEach(() => {
  cleanup()
  useAppStore.setState({ servers: [] })
  useSettings.setState({ route: null })
})
const sent = (name: string) =>
  vi.mocked(invokeBridge).mock.calls.filter(([command]) => command === name)
const event = (payload: AppEvent['event']) =>
  act(async () => receiveChatEvent({ serverId: 's', event: payload } as AppEvent))

function Strip({ connected = true }: { connected?: boolean }) {
  const follows = useFollowed('s', String(own), connected)
  return (
    <TopicStrip
      server="s"
      own={String(own)}
      channel="general"
      place="#general"
      topic={ferry}
      {...{ connected, follows }}
    />
  )
}

it('follows and stops, and says what that means', async () => {
  render(<Strip />)
  const button = screen.getByRole('button')
  expect(button).toHaveAccessibleName('Follow')
  expect(button).toHaveAccessibleDescription('Get notified about The Last Ferry')
  fireEvent.click(button)
  await screen.findByText('You’ll be notified about The Last Ferry')
  expect(invokeBridge).toHaveBeenCalledWith('follow_topic', {
    serverId: 's',
    topicId: 'ferry',
    followed: true,
  })
  expect(button).toHaveAccessibleName('Following')
  fireEvent.click(button)
  await screen.findByText('Get notified about The Last Ferry')
  expect(server).toEqual([])
})

it('keeps up with other devices, also while the list is on its way', async () => {
  let arrive!: (rows: FollowedTopicView[]) => void
  list = () => new Promise((resolve) => (arrive = resolve))
  render(<Strip />)
  const early = arrive
  await event({ kind: 'topicFollowChanged', topic: 'ferry', followed: true })
  await act(async () => early([]))
  // The first answer was older than the change, so it is read again.
  expect(sent('followed_topics')).toHaveLength(2)
  await act(async () => arrive([ferry]))
  await screen.findByRole('button', { name: 'Following' })
  await event({ kind: 'topicFollowChanged', topic: 'ferry', followed: false })
  await screen.findByRole('button', { name: 'Follow' })
})

it('says so when nothing changed, and lets the member try again', async () => {
  const works = answer
  answer = async () => {
    throw { code: 'timeout', message: 'no answer' }
  }
  render(<Strip />)
  fireEvent.click(screen.getByRole('button'))
  await screen.findByText('Couldn’t follow. Nothing changed.')
  answer = works
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
  await screen.findByText('You’ll be notified about The Last Ferry')

  answer = async () => {
    throw { code: 'timeout', message: 'no answer' }
  }
  fireEvent.click(screen.getByRole('button', { name: 'Following' }))
  await screen.findByText('Couldn’t unfollow. Nothing changed.')
})

it('believes the server when only the answer was lost', async () => {
  answer = async () => {
    server = [ferry]
    throw { code: 'timeout', message: 'no answer' }
  }
  render(<Strip />)
  fireEvent.click(screen.getByRole('button'))
  await screen.findByText('You’ll be notified about The Last Ferry')
})

it('names the limit', async () => {
  answer = async () => {
    throw { code: 'server_6', message: 'you can follow at most 500 topics' }
  }
  render(<Strip />)
  fireEvent.click(screen.getByRole('button'))
  await screen.findByText('You already follow 500 topics here.')
})

it('says what keeps a followed topic quiet, and where to change it', async () => {
  server = [ferry]
  render(<Strip />)
  await screen.findByRole('button', { name: 'Following' })
  const set = (change: Partial<Preferences>) =>
    act(() => saveNotificationPreferences({ ...defaults, ...change }))
  await set({ channels: { 's/general': 'none' } })
  expect(screen.getByText('#general is set to None, so you won’t be notified.')).toBeInTheDocument()
  await set({ dnd: true })
  expect(screen.getByText('Do not disturb is on, so you won’t be notified.')).toBeInTheDocument()
  await set({ mutedServers: ['s'] })
  expect(screen.getByText('Night Shift is muted, so you won’t be notified.')).toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Change in Settings' }))
  expect(useSettings.getState().route).toMatchObject({ section: 'notifications', atServer: true })
})

it('cannot follow while disconnected', () => {
  render(<Strip connected={false} />)
  expect(screen.getByRole('button', { name: 'Follow' })).toBeDisabled()
})

const settings = () =>
  render(
    <FollowedTopics
      server="s"
      label="Night Shift"
      own={String(own)}
      channels={[{ id: 'general', kind: 2, name: 'general' }] as ChannelView[]}
      connected
    />,
  )

it('lists what is followed and keeps a row that was unfollowed', async () => {
  server = [ferry, notes]
  settings()
  const [first, second] = await screen.findAllByRole('listitem')
  expect(first).toHaveTextContent('Jellyfin in #general')
  // A channel the member can’t see any more is left out.
  expect(within(second!).getByText('Home server')).toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Unfollow The Last Ferry' }))
  await within(first!).findByText('Not following')
  expect(server).toEqual([notes])
  fireEvent.click(screen.getByRole('button', { name: 'Follow The Last Ferry' }))
  await within(first!).findByText('Jellyfin in #general')
  expect(screen.getAllByRole('listitem')).toHaveLength(2)
})

it('adds a topic followed on another device', async () => {
  settings()
  await screen.findByText(
    'You don’t follow anything in Night Shift yet. Choose Follow on a card in chat.',
  )
  server = [ferry]
  await event({ kind: 'topicFollowChanged', topic: 'ferry', followed: true })
  await screen.findByRole('button', { name: 'Unfollow The Last Ferry' })
})

it('can load the list again', async () => {
  list = async () => {
    throw new Error('no')
  }
  settings()
  await screen.findByRole('alert')
  list = async () => [ferry]
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
  await waitFor(() => expect(screen.getAllByRole('listitem')).toHaveLength(1))
})
