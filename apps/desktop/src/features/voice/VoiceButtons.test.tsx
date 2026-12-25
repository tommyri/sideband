import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { invokeBridge } from '../../lib/tauri'
import { joinVoice } from './api'
import { useJoinAudio } from './joinAudio'
import { joinRoom, runVoice, useVoiceStore } from './store'
import { LeaveButton, MicrophoneButtons } from './VoiceButtons'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))

beforeEach(() => {
  vi.mocked(invokeBridge).mockResolvedValue(undefined)
  render(<MicrophoneButtons />)
})

afterEach(() => {
  cleanup()
  useJoinAudio.setState(useJoinAudio.getInitialState())
  useVoiceStore.setState(useVoiceStore.getInitialState())
  vi.clearAllMocks()
})

const button = (name: string) => screen.getByRole('button', { name })

it('prepares both gates locally before the first voice join', async () => {
  fireEvent.click(button('Mute'))
  fireEvent.click(button('Deafen'))
  expect(button('Unmute')).toBeDisabled()
  expect(button('Undeafen')).toHaveAttribute('aria-pressed', 'true')
  expect(invokeBridge).not.toHaveBeenCalled()
  await joinVoice('club', 'studio')
  expect(invokeBridge).toHaveBeenCalledExactlyOnceWith('join_voice', {
    serverId: 'club',
    channelId: 'studio',
    startMuted: true,
    startDeafened: true,
  })
})

it.each([false, true])(
  'undeafen restores the previous microphone state (muted %s)',
  async (muted) => {
    if (muted) fireEvent.click(button('Mute'))
    fireEvent.click(button('Deafen'))
    fireEvent.click(button('Undeafen'))
    expect(button(muted ? 'Unmute' : 'Mute')).toBeEnabled()
    await joinVoice('club', 'studio')
    expect(invokeBridge).toHaveBeenCalledExactlyOnceWith('join_voice', {
      serverId: 'club',
      channelId: 'studio',
      startMuted: muted,
      startDeafened: false,
    })
  },
)

it('locks controls during joins and uses explicit recovery state when rejoining', async () => {
  act(() => useVoiceStore.setState({ busy: true }))
  expect(button('Mute')).toBeDisabled()
  expect(button('Deafen')).toBeDisabled()
  await joinVoice('club', 'studio', { muted: true, deafened: true })
  expect(invokeBridge).toHaveBeenCalledExactlyOnceWith('join_voice', {
    serverId: 'club',
    channelId: 'studio',
    startMuted: true,
    startDeafened: true,
  })
})

describe('leaving while another voice action waits for its server', () => {
  // Commands answer when the test says so.
  const waiting = () => {
    const answers: Record<string, { ok: () => void; fail: (error: unknown) => void }> = {}
    vi.mocked(invokeBridge).mockImplementation((command) =>
      ['leave_voice', 'join_voice', 'member_action'].includes(command)
        ? new Promise((resolve, reject) => {
            answers[command] = { ok: () => resolve(undefined), fail: reject }
          })
        : Promise.resolve(undefined),
    )
    render(<LeaveButton />)
    return answers
  }

  it('leaves at once and still reports a moderator action', async () => {
    const answers = waiting()
    const moving = runVoice(() => invokeBridge<void>('member_action'), 'Couldn’t kick Mina')
    expect(button('Leave voice')).toBeEnabled()
    fireEvent.click(button('Leave voice'))
    expect(invokeBridge).toHaveBeenLastCalledWith('leave_voice')
    await act(async () => answers.leave_voice!.ok())
    // The other action is not over, so its controls stay locked.
    expect(useVoiceStore.getState().busy).toBe(true)
    await act(async () => {
      answers.member_action!.fail({ code: 'timeout', message: 'The server did not answer.' })
      await moving
    })
    expect(useVoiceStore.getState()).toMatchObject({
      busy: false,
      error: 'Couldn’t kick Mina. The server didn’t answer in time.',
    })
  })

  it('shows no error and stays on the page when a join is cancelled', async () => {
    const answers = waiting()
    const select = vi.fn()
    useVoiceStore.setState({ select })
    let joining!: Promise<void>
    await act(async () => {
      joining = joinRoom({ serverId: 'club', channelId: 'studio' })
    })
    fireEvent.click(button('Leave voice'))
    await act(async () => {
      answers.leave_voice!.ok()
      answers.join_voice!.fail({ code: 'voice_cancelled', message: 'You left voice.' })
      await joining
    })
    expect(useVoiceStore.getState()).toMatchObject({ busy: false, joining: null, error: '' })
    expect(select).not.toHaveBeenCalled()
  })
})
