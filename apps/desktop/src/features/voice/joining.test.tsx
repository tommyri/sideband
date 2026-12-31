import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { ActiveVoiceView } from '../../lib/generated/ActiveVoiceView'
import type { ApiError } from '../../lib/generated/ApiError'
import type { ServerView } from '../../lib/generated/ServerView'
import { revisions } from '../../lib/view-revisions'
import { useAppStore } from '../../store/app-store'
import { JoinButton, JoinGuidance } from '../channels/RoomActions'
import { defaults, useAudioStore } from '../settings/audio/store'
import type { Share } from '../stream/api'
import { useStreams } from '../stream/store'
import { getServerView, joinVoice, leaveVoice, voiceControl } from './api'
import {
  deviceRouteChanged,
  disconnectFrom,
  joinRoom,
  runVoice,
  showVoiceError,
  useVoiceStore,
  voiceMoved,
  voiceReason,
} from './store'
import { VoiceDock } from './VoiceDock'

vi.mock(import('./api'), async (original) => ({
  ...(await original()),
  getServerView: vi.fn(),
  joinVoice: vi.fn(),
  leaveVoice: vi.fn(),
  voiceControl: vi.fn(),
}))
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(async () => null), isTauri: () => false }))

const room = (id: string, name: string) => ({
  id,
  name,
  parentId: null,
  kind: 3,
  roomChat: true,
  profile: 'voice',
  position: 0,
  slowModeSeconds: 0,
  userLimit: null,
  canJoin: true,
  canSpeak: true,
  unread: false,
  mentions: 0,
})
const green = room('green', 'Green Room')
const back = room('back', 'Backstage')
const view = {
  ownUserId: 'own',
  channels: [green, back],
  directMessages: [],
  members: [],
  participants: [],
  activeVoice: null,
} as unknown as ServerView
const seat = (channelId: string): ActiveVoiceView => ({
  playbackSession: channelId,
  serverId: 'night',
  channelId,
  muted: false,
  deafened: false,
  ready: true,
})

type Answer = { ok: () => void; fail: (error: unknown) => void }
let answers: Answer[]
const waiting = () =>
  new Promise<void>((resolve, reject) => answers.push({ ok: resolve, fail: reject }))
const state = useVoiceStore.getState
const pass = (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)))
const press = (name: string) => act(async () => void fireEvent.click(button(name)))
const button = (name: string) => screen.getByRole('button', { name })
const bar = () => screen.queryByRole('region', { name: 'Voice controls' })
const row = () => document.querySelector('.voice-message')
const target = (channelId: string) => ({ serverId: 'night', channelId })
const start = (channelId: string) => act(async () => void joinRoom(target(channelId)))
const late = { code: 'timeout', message: 'request timed out; its outcome may be unknown' }
const said = () => screen.getByTestId('voice-announcement').textContent

function page(open = green) {
  return render(
    <>
      <JoinButton server="night" channel={open} connected />
      <JoinGuidance server="night" channel={open} connected />
      <div className="chat-composer">
        <textarea aria-label="Message box" aria-autocomplete="list" />
      </div>
      <VoiceDock />
    </>,
  )
}

beforeEach(() => {
  vi.useFakeTimers()
  answers = []
  vi.mocked(joinVoice).mockImplementation(waiting)
  vi.mocked(leaveVoice).mockResolvedValue()
  vi.mocked(voiceControl).mockResolvedValue()
  vi.mocked(getServerView).mockResolvedValue(view)
  HTMLDialogElement.prototype.showModal = vi.fn()
  HTMLDialogElement.prototype.close = vi.fn()
  useAudioStore.setState({ preferences: { ...defaults, mode: 'vad' }, loaded: true })
  useAppStore.setState({
    selectedServerId: 'night',
    servers: [
      {
        id: 'night',
        label: 'Night Shift',
        host: 'night.example',
        port: 443,
        httpsPort: 443,
        unread: 0,
        status: { kind: 'connected' },
        // A desktop with scoped updates never reads everything after an action.
        stamp: { serverId: 'night', accountId: 'own', generation: 1, sequence: 1, views: [] },
      },
    ],
  })
  revisions.install({ servers: useAppStore.getState().servers })
  useVoiceStore.setState({ views: { night: view } })
})
afterEach(() => {
  cleanup()
  // The next join waits for a leave that has not been answered.
  for (const answer of answers) answer.ok()
  vi.clearAllTimers()
  vi.useRealTimers()
  useVoiceStore.setState(useVoiceStore.getInitialState(), true)
  useAppStore.setState({ servers: [] })
  vi.clearAllMocks()
})

describe('joining a first room', () => {
  it('changes the button at once and opens the bar with Cancel after half a second', async () => {
    page()
    button('Join voice').focus()
    await press('Join voice')
    const joining = button('Joining…')
    expect(joining).toHaveFocus()
    expect(joining).toHaveAttribute('aria-disabled', 'true')
    expect(joining).not.toBeDisabled()
    expect(said()).toBe('Joining Green Room')
    await pass(499)
    expect(bar()).toBeNull()
    await pass(1)
    expect(bar()).toHaveTextContent('Green Room')
    expect(bar()).toHaveTextContent('Joining voice… · Mic off')
    expect(within(bar()!).getAllByRole('button')).toHaveLength(1)
    expect(button('Cancel')).toBeVisible()
    await pass(3500)
    expect(bar()).toHaveTextContent('Taking longer than usual · Mic off')
    expect(said()).toBe('This is taking longer than usual. Cancel is in the voice bar.')
  })

  it('opens the bar once, already complete, when the join is quick', async () => {
    page()
    await start('green')
    await pass(200)
    act(() => useVoiceStore.setState({ active: seat('green') }))
    expect(bar()).toHaveTextContent('Green RoomNight Shift')
    expect(screen.queryByRole('button', { name: 'Cancel' })).toBeNull()
    await act(async () => answers[0]!.ok())
    expect(state()).toMatchObject({ joining: null, busy: false })
    expect(state().selected.night).toBe('green')
    await pass(5000)
    expect(bar()).toHaveTextContent('Green RoomNight Shift')
  })

  it('keeps the bar until voice is there, so that it never closes in between', async () => {
    page()
    await start('green')
    await pass(600)
    await act(async () => answers[0]!.ok())
    expect(bar()).toHaveTextContent('Joining voice…')
    act(() => useVoiceStore.setState({ active: seat('green') }))
    expect(bar()).toHaveTextContent('Green RoomNight Shift')
    await pass(0)
    expect(state().joining).toBeNull()
  })

  it('cancels without waiting for the server, and a late answer changes nothing', async () => {
    vi.mocked(leaveVoice).mockImplementation(waiting)
    page()
    await start('green')
    await pass(500)
    button('Cancel').focus()
    await press('Cancel')
    expect(leaveVoice).toHaveBeenCalledOnce()
    expect(bar()).toBeNull()
    expect(button('Join voice')).toHaveFocus()
    expect(said()).toBe('Cancelled. You’re not in voice.')
    await act(async () => answers[0]!.ok())
    await pass(5000)
    expect(bar()).toBeNull()
    expect(state()).toMatchObject({ joining: null, failed: null, error: '' })
    expect(state().selected.night).toBeUndefined()
  })

  it('shows no message when a cancelled join fails late', async () => {
    page()
    await start('green')
    await pass(500)
    await press('Cancel')
    await act(async () => answers[0]!.fail(late))
    expect(screen.queryByRole('alert')).toBeNull()
    expect(bar()).toBeNull()
  })

  it('returns to the message box when the page has no Join voice', async () => {
    render(
      <>
        <div className="chat-composer">
          <textarea aria-label="Message box" aria-autocomplete="list" />
        </div>
        <VoiceDock />
      </>,
    )
    await start('green')
    await pass(500)
    button('Cancel').focus()
    await press('Cancel')
    expect(screen.getByLabelText('Message box')).toHaveFocus()
  })

  it('leaves the focus alone when it is somewhere else', async () => {
    page()
    await start('green')
    await pass(500)
    screen.getByLabelText('Message box').focus()
    await press('Cancel')
    expect(screen.getByLabelText('Message box')).toHaveFocus()
  })

  it('ignores a click where Cancel was, until 0.3 seconds after the bar changes', async () => {
    page()
    const send = vi.fn()
    window.addEventListener('click', send)
    await start('green')
    await pass(500)
    const place = { left: 100, right: 192, top: 500, bottom: 536 }
    vi.spyOn(button('Cancel'), 'getBoundingClientRect').mockReturnValue(place as DOMRect)
    act(() => useVoiceStore.setState({ active: seat('green') }))
    const composer = screen.getByLabelText('Message box')
    const at = { clientX: 150, clientY: 520, detail: 1 }
    fireEvent.click(composer, at)
    expect(send).not.toHaveBeenCalled()
    fireEvent.click(composer, { ...at, clientX: 20 })
    // The keyboard has no place on the screen.
    fireEvent.click(composer, { detail: 0 })
    expect(send).toHaveBeenCalledTimes(2)
    await pass(300)
    fireEvent.click(composer, at)
    expect(send).toHaveBeenCalledTimes(3)
    window.removeEventListener('click', send)
  })

  it('leaves voice when Cancel was pressed as the join finished', async () => {
    page()
    await start('green')
    await pass(500)
    const place = { left: 100, right: 192, top: 500, bottom: 536 }
    vi.spyOn(button('Cancel'), 'getBoundingClientRect').mockReturnValue(place as DOMRect)
    fireEvent.pointerDown(button('Cancel'), { clientX: 150, clientY: 520, button: 0 })
    act(() => useVoiceStore.setState({ active: seat('green') }))
    await act(async () => {
      fireEvent.pointerUp(document.body, { clientX: 150, clientY: 520, button: 0 })
    })
    expect(leaveVoice).toHaveBeenCalledOnce()
  })
})

describe('a join that fails', () => {
  it('keeps the same bar with the reason, Try again and Dismiss', async () => {
    page()
    await start('green')
    await pass(500)
    button('Cancel').focus()
    await act(async () => answers[0]!.fail(late))
    expect(bar()).toHaveTextContent('Green Room')
    expect(bar()).toHaveTextContent('Couldn’t join · Night Shift didn’t answer in time')
    expect(bar()).not.toHaveTextContent('no longer in voice')
    expect(screen.getByRole('alert')).toHaveTextContent(
      'Couldn’t join Green Room. Night Shift didn’t answer in time.',
    )
    expect(button('Try again')).toHaveFocus()
    expect(button('Join voice')).toBeEnabled()

    await press('Try again')
    expect(bar()).toHaveTextContent('Joining voice… · Mic off')
    expect(screen.queryByRole('alert')).toBeNull()
    expect(joinVoice).toHaveBeenCalledTimes(2)
    act(() => useVoiceStore.setState({ active: seat('green') }))
    await act(async () => answers[1]!.ok())
    expect(state()).toMatchObject({ joining: null, failed: null })
  })

  it('opens the bar at once when it fails before the bar was there', async () => {
    page()
    await start('green')
    await pass(100)
    await act(async () => answers[0]!.fail({ code: 'server_2', message: 'voice channel is full' }))
    expect(bar()).toHaveTextContent('Couldn’t join · The room is full')
    // It did not take the focus from the page.
    expect(document.body).toHaveFocus()
    await pass(10_000)
    expect(bar()).toHaveTextContent('Couldn’t join · The room is full')
    button('Dismiss message').focus()
    await press('Dismiss message')
    expect(bar()).toBeNull()
    expect(button('Join voice')).toHaveFocus()
  })

  it('has no Try again once the member may not join the room', async () => {
    page()
    await start('green')
    await act(async () => answers[0]!.fail({ code: 'server_2', message: 'missing connect' }))
    expect(button('Try again')).toBeVisible()
    const closed = { ...view, channels: [{ ...green, canJoin: false }, back] }
    act(() => useVoiceStore.setState({ views: { night: closed } }))
    expect(screen.queryByRole('button', { name: 'Try again' })).toBeNull()
    expect(button('Dismiss message')).toBeVisible()
  })

  it('closes with the next voice action', async () => {
    page()
    await start('green')
    await act(async () => answers[0]!.fail(late))
    await start('back')
    expect(state().failed).toBeNull()
    expect(bar()).toHaveTextContent('Backstage')
  })
})

describe('switching, moving and choosing again', () => {
  beforeEach(() => useVoiceStore.setState({ active: seat('green') }))

  it('changes the bar at once and keeps Leave voice in its place', async () => {
    page(back)
    await press('Switch voice to Backstage')
    expect(bar()).toHaveTextContent('BackstageJoining voice… · Mic off')
    expect(screen.queryByRole('button', { name: 'Cancel' })).toBeNull()
    for (const name of ['Mute', 'Deafen', 'Share screen', 'More voice actions'])
      expect(within(bar()!).getByRole('button', { name })).toBeDisabled()
    await pass(4000)
    expect(said()).toBe('This is taking longer than usual. Leave voice is in the voice bar.')
    await press('Leave voice')
    expect(bar()).toBeNull()
    expect(leaveVoice).toHaveBeenCalledOnce()
  })

  it('says that a failed switch ended voice', async () => {
    page(back)
    await start('back')
    act(() => useVoiceStore.setState({ active: null }))
    await act(async () => answers[0]!.fail(late))
    expect(bar()).toHaveTextContent(
      'Couldn’t join · Night Shift didn’t answer in time · No longer in voice',
    )
    expect(screen.getByRole('alert')).toHaveTextContent('You’re no longer in voice.')
  })

  it('keeps the current room when the server refuses the switch at once', async () => {
    page(back)
    await start('back')
    await act(async () => answers[0]!.fail({ code: 'server_2', message: 'missing connect' }))
    expect(bar()).toHaveTextContent('Green Room')
    expect(button('Leave voice')).toBeEnabled()
    expect(screen.getByRole('alert')).toHaveTextContent(
      'Couldn’t join Backstage. You don’t have permission.',
    )
    expect(screen.queryByText(/no longer in voice/i)).toBeNull()
  })

  it('follows a moderator without changing the page, and says when that fails', async () => {
    page()
    act(() => voiceMoved({ ...target('back'), ended: false, error: null }))
    act(() => useVoiceStore.setState({ active: null }))
    expect(bar()).toHaveTextContent('Backstage')
    expect(bar()).toHaveTextContent('Moved here · Joining voice… · Mic off')
    expect(said()).toBe('A moderator moved you to Backstage. Joining.')
    await pass(4000)
    expect(bar()).toHaveTextContent('Moved here · Taking longer than usual · Mic off')
    act(() => voiceMoved({ ...target('back'), ended: true, error: late as never }))
    expect(bar()).toHaveTextContent(
      'Couldn’t move you here · Night Shift didn’t answer in time · No longer in voice',
    )
    expect(state().selected.night).toBeUndefined()
    await press('Try again')
    expect(joinVoice).toHaveBeenCalledWith('night', 'back', { muted: true, deafened: false })
  })

  it('ends the wait when voice arrives a moment after the move', async () => {
    page()
    act(() => voiceMoved({ ...target('back'), ended: false, error: null }))
    await pass(400)
    act(() => voiceMoved({ ...target('back'), ended: true, error: null }))
    await pass(200)
    await act(async () => useVoiceStore.setState({ active: seat('back') }))
    expect(state().joining).toBeNull()
    await pass(5000)
    expect(said()).toBe('')
  })

  it('lets a room chosen during a move win over the move', async () => {
    page()
    act(() => voiceMoved({ ...target('back'), ended: false, error: null }))
    await start('green')
    act(() => voiceMoved({ ...target('back'), ended: true, error: null }))
    expect(state().joining).toMatchObject({ channelId: 'green' })
  })
})

describe('the last choice', () => {
  it('wins over a join that is still waiting', async () => {
    page(back)
    await start('green')
    await pass(500)
    expect(
      screen.getByText('This cancels joining Green Room. Your mic transmits when you speak.'),
    ).toBeVisible()
    await press('Join voice')
    expect(bar()).toHaveTextContent('Backstage')
    expect(button('Cancel')).toBeVisible()
    await act(async () => answers[0]!.fail({ code: 'voice_cancelled', message: '' }))
    expect(bar()).toHaveTextContent('Backstage')
    await act(async () => answers[1]!.fail(late))
    expect(bar()).toHaveTextContent('Couldn’t join · Night Shift didn’t answer in time')
  })

  it('keeps a join that was pressed while the start of a move was on its way', async () => {
    useVoiceStore.setState({ active: seat('green') })
    page(back)
    const old = { ...target('green'), error: null }
    await start('back')
    act(() => voiceMoved({ ...old, ended: false }))
    expect(state().joining).toMatchObject({ channelId: 'back', moved: false })
    // The join ended the move, which is no reason to stop waiting for the join.
    act(() => voiceMoved({ ...old, ended: true, error: { code: 'voice_cancelled' } as ApiError }))
    expect(bar()).toHaveTextContent('BackstageJoining voice…')
    await act(async () => answers[0]!.fail(late))
    expect(screen.getByRole('alert')).toHaveTextContent('Couldn’t join Backstage.')
  })

  it('follows a move that comes after the join has arrived', async () => {
    page(back)
    await start('back')
    act(() => useVoiceStore.setState({ active: seat('back') }))
    act(() => voiceMoved({ ...target('green'), ended: false, error: null }))
    expect(state().joining).toMatchObject({ channelId: 'green', moved: true })
  })

  it('does not ask twice for the same room', async () => {
    page()
    await start('green')
    await press('Joining…')
    await start('green')
    expect(joinVoice).toHaveBeenCalledOnce()
  })

  it('disconnects while a join waits, and ends only a join on that server', async () => {
    page()
    const leave = vi.fn(async () => {})
    await start('green')
    await pass(500)
    await act(async () => void disconnectFrom('other', leave))
    expect(leave).toHaveBeenCalledOnce()
    expect(bar()).toHaveTextContent('Joining voice…')
    await act(async () => void disconnectFrom('night', leave))
    expect(leave).toHaveBeenCalledTimes(2)
    expect(bar()).toBeNull()
  })

  it('keeps mute and other actions waiting for the room', async () => {
    page()
    await start('green')
    const action = vi.fn(async () => {})
    await act(async () => void runVoice(action, 'Couldn’t mute'))
    expect(action).not.toHaveBeenCalled()
  })
})

describe('other voice messages', () => {
  beforeEach(() => useVoiceStore.setState({ active: seat('green') }))

  it('shows an error in voice in its own row and keeps the room and its controls', async () => {
    vi.mocked(voiceControl).mockRejectedValue(late)
    page()
    await press('Mute')
    expect(screen.getByRole('alert')).toHaveTextContent(
      'Couldn’t mute. Night Shift didn’t answer in time.',
    )
    expect(bar()).toHaveTextContent('Green Room')
    expect(button('Leave voice')).toBeEnabled()
    await pass(60_000)
    expect(screen.getByRole('alert')).toBeVisible()
    vi.mocked(voiceControl).mockResolvedValue()
    await press('Mute')
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it.each([
    ['missing mute members', 'You don’t have permission. Your roles or channel permissions'],
    ['voice channel is full', 'The room is full.'],
    ['user cannot be messaged', 'User cannot be messaged.'],
    ['you are timed out on this server', 'You are timed out on this server.'],
    ['', 'Please try again.'],
  ])('gives the server’s own reason for a refusal: %s', (message, reason) => {
    expect(voiceReason({ code: 'server_2', message })).toContain(reason)
    expect(voiceReason({ code: 'server_2', message }).includes('permission')).toBe(
      message.startsWith('missing'),
    )
  })

  it('shows the latest error first, then the notice', async () => {
    page()
    act(() =>
      useVoiceStore.setState({
        deviceNotice: 'The microphone is sending silence.',
        deviceRoute: 'Audio output unavailable; using the system default.',
      }),
    )
    expect(row()).toHaveTextContent('The microphone is sending silence.')
    expect(screen.getByTestId('voice-notice')).toHaveTextContent(
      'The microphone is sending silence.',
    )
    act(() => showVoiceError('Couldn’t copy the user ID.'))
    expect(row()).toHaveTextContent('Couldn’t copy the user ID.')
    await press('Dismiss message')
    expect(row()).toHaveTextContent('The microphone is sending silence.')
    await press('Dismiss message')
    expect(row()).toHaveTextContent('Audio output unavailable')
    await press('Dismiss message')
    expect(screen.queryByRole('button', { name: 'Dismiss message' })).toBeNull()
  })

  it('closes a device notice when the device works, and shows the next one', async () => {
    page()
    const lost = 'Microphone disconnected. Reconnecting…'
    act(() => deviceRouteChanged(lost))
    await press('Dismiss message')
    act(() => deviceRouteChanged(lost))
    expect(row()).toBeNull()
    act(() => deviceRouteChanged(''))
    act(() => deviceRouteChanged(lost))
    expect(row()).toHaveTextContent(lost)
    act(() => deviceRouteChanged(''))
    expect(row()).toBeNull()
  })

  it('says once that sharing stopped, in the same row', async () => {
    const share = {
      id: 'share-1',
      state: 'stopped',
      error: 'The window was closed',
    } as unknown as Share
    useStreams.setState({ views: { night: { canShare: true, tracks: [], share, watching: [] } } })
    page()
    expect(row()).toHaveTextContent('Screen sharing stopped. The window was closed.')
    await press('Dismiss message')
    cleanup()
    page()
    expect(row()).toBeNull()
    useStreams.setState({ views: {} })
  })

  it('shows an error in a row by itself outside voice', async () => {
    useVoiceStore.setState({ active: null })
    page()
    act(() => showVoiceError('Couldn’t ban Mina. You don’t have permission.'))
    expect(screen.getByRole('alert')).toHaveTextContent('Couldn’t ban Mina.')
    expect(bar()).toBeNull()
    // The account controls still prepare the microphone for the next join.
    expect(button('Mute')).toBeEnabled()
  })
})
