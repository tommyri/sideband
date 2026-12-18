import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { invokeBridge } from '../../lib/tauri'
import { joinVoice } from './api'
import { useJoinAudio } from './joinAudio'
import { useVoiceStore } from './store'
import { MicrophoneButtons } from './VoiceButtons'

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
