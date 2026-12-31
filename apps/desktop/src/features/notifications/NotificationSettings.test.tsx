import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { NotificationSettings } from './NotificationSettings'
import { useAppStore } from '../../store/app-store'
import { useVoiceStore } from '../voice/store'
import type { ServerView } from '../../lib/generated/ServerView'
import { defaults, silencedBy, soundGroups, type Preferences, type SoundPack } from './model'
import { invokeBridge } from '../../lib/tauri'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  bridge(defaults)
})
/** What native code answers. */
function bridge(preferences: Preferences, packs: SoundPack[] = [], volumeOff = false) {
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'notification_preferences')
      return { preferences: structuredClone(preferences), volumeOff }
    if (command === 'sound_packs') return packs
  })
}
afterEach(() => {
  cleanup()
  vi.clearAllMocks()
})
it('names what silences a channel, and leaves the default alone', () => {
  const p = { ...defaults, channels: { 's/c': 'none' as const, 's/all': 'all' as const } }
  expect(silencedBy(defaults, 's', 'c')).toBeNull()
  expect(silencedBy(p, 's', 'all')).toBeNull()
  expect(silencedBy(p, 'other', 'c')).toBeNull()
  expect(silencedBy(p, 's', 'c')).toBe('channel')
  expect(silencedBy({ ...p, mutedServers: ['s'] }, 's', 'c')).toBe('server')
  expect(silencedBy({ ...p, mutedServers: ['s'], dnd: true }, 's', 'c')).toBe('dnd')
})
it('offers notification levels only for voice rooms with visible chat', async () => {
  const view = {
    channels: [
      { id: 'room', kind: 3, name: 'Green Room', roomChat: true },
      { id: 'voice-only', kind: 3, name: 'Studio' },
    ],
    directMessages: [],
  } as unknown as ServerView
  useAppStore.setState({ selectedServerId: 'night' })
  useVoiceStore.setState({ views: { night: view } })
  try {
    render(<NotificationSettings close={() => {}} />)
    expect(await screen.findByLabelText('Notifications for Green Room')).toHaveValue('mentions')
    expect(screen.queryByLabelText('Notifications for Studio')).toBeNull()
  } finally {
    cleanup()
    useAppStore.setState({ selectedServerId: null })
    useVoiceStore.setState({ views: {} })
  }
})
it('does not request permissions or send notifications on opening; saves only explicitly', async () => {
  render(<NotificationSettings close={() => {}} />)
  await waitFor(() => expect(screen.getByLabelText('Do not disturb')).toBeEnabled())
  expect(saveButton()).toBeDisabled()
  expect(invokeBridge).toHaveBeenCalledTimes(2)
  expect(screen.getByLabelText('Show message text')).not.toBeChecked()
  fireEvent.click(screen.getByLabelText('Do not disturb'))
  fireEvent.click(screen.getByRole('button', { name: 'Save changes' }))
  await screen.findByText('Changes saved')
  expect(invokeBridge).toHaveBeenCalledWith('save_notification_preferences', {
    preferences: { ...defaults, dnd: true },
  })
  expect(invokeBridge).not.toHaveBeenCalledWith('test_notification')
})
it('persists explicit opt-in before sending a test and surfaces errors', async () => {
  render(<NotificationSettings close={() => {}} />)
  await waitFor(() => expect(screen.getByLabelText('Do not disturb')).toBeEnabled())
  expect(saveButton()).toBeDisabled()
  fireEvent.click(screen.getByLabelText('Desktop notifications'))
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'test_notification') throw new Error('OS notification failure')
  })
  fireEvent.click(screen.getByRole('button', { name: 'Save and send test notification' }))
  await screen.findByRole('alert')
  expect(screen.getByRole('alert')).toHaveTextContent('OS notification failure')
  expect(invokeBridge).toHaveBeenCalledWith('save_notification_preferences', {
    preferences: { ...defaults, desktop: true },
  })
})
const saveButton = () => screen.getByRole('button', { name: 'Save changes' })
const sounds = soundGroups.flatMap(([, rows]) => [...rows])
const preview = (label: string) => screen.getByRole('button', { name: 'Preview ' + label })
const toggle = (name: string) => screen.getByRole('switch', { name })

it('previews every sound independently, including disabled sounds, without saving or sending a test', async () => {
  render(<NotificationSettings close={() => {}} />)
  await waitFor(() => expect(toggle('Do not disturb')).toBeEnabled())
  expect(sounds).toHaveLength(13)
  for (const [key, label] of sounds) {
    const control = toggle(label)
    expect(control).toBeChecked()
    fireEvent.click(control)
    expect(control).not.toBeChecked()
    fireEvent.click(preview(label))
    await waitFor(() =>
      expect(invokeBridge).toHaveBeenLastCalledWith('preview_notification_sound', {
        cue: key,
        pack: null,
      }),
    )
    await waitFor(() => expect(preview(label)).not.toHaveAttribute('data-playing'))
    expect(control).not.toBeChecked()
  }
  expect(invokeBridge).toHaveBeenCalledTimes(15)
  fireEvent.click(toggle('Mute'))
  fireEvent.click(saveButton())
  await screen.findByText('Changes saved')
  expect(invokeBridge).toHaveBeenLastCalledWith('save_notification_preferences', {
    preferences: {
      ...defaults,
      disabledSounds: sounds.map(([key]) => key).filter((key) => key !== 'mute'),
    },
  })
})

it('stops a preview, and lets another one take over', async () => {
  const { unmount } = render(<NotificationSettings close={() => {}} />)
  await waitFor(() => expect(toggle('Do not disturb')).toBeEnabled())
  const calls: string[] = []
  const finish: (() => void)[] = []
  vi.mocked(invokeBridge).mockImplementation((command: string, args?: Record<string, unknown>) => {
    calls.push(String(args?.cue ?? command))
    if (command === 'stop_sound_preview') finish.pop()?.()
    return command === 'preview_notification_sound'
      ? new Promise<void>((resolve) => finish.push(resolve))
      : Promise.resolve()
  })
  const stop = (label: string) => screen.getByRole('button', { name: 'Stop ' + label })
  fireEvent.click(preview('Mentions'))
  await waitFor(() => expect(calls).toEqual(['mention']))
  fireEvent.click(preview('Mute'))
  expect(preview('Mentions')).toBeEnabled()
  await waitFor(() => expect(calls).toEqual(['mention', 'stop_sound_preview', 'mute']))
  fireEvent.click(stop('Mute'))
  expect(preview('Mute')).toHaveTextContent('Preview')
  fireEvent.click(preview('Mute'))
  await waitFor(() => expect(calls.slice(3)).toEqual(['stop_sound_preview', 'mute']))
  unmount()
  expect(calls.at(-1)).toBe('stop_sound_preview')
})

it('keeps previews quiet until Do not disturb is cleared and saved', async () => {
  bridge({ ...defaults, dnd: true, disabledSounds: ['mention'] }, [], false)
  render(<NotificationSettings close={() => {}} />)
  await waitFor(() => expect(toggle('Do not disturb')).toBeEnabled())
  expect(toggle('Mentions')).not.toBeChecked()
  expect(preview('Mentions')).toBeDisabled()
  fireEvent.click(toggle('Do not disturb'))
  expect(preview('Mentions')).toBeDisabled()
  fireEvent.click(saveButton())
  await waitFor(() => expect(preview('Mentions')).toBeEnabled())
  fireEvent.click(toggle('Do not disturb'))
  expect(preview('Mentions')).toBeDisabled()
})

it('leaves switches editable at zero volume and explains how to hear previews', async () => {
  bridge(defaults, [], true)
  render(<NotificationSettings close={() => {}} />)
  await screen.findByText(/Volume is off/)
  expect(preview('Connection lost')).toBeDisabled()
  fireEvent.click(toggle('Connection lost'))
  expect(toggle('Connection lost')).not.toBeChecked()
})

it('retains a draft and retries after preview or save fails', async () => {
  render(<NotificationSettings close={() => {}} />)
  await waitFor(() => expect(toggle('Do not disturb')).toBeEnabled())
  fireEvent.click(toggle('Direct messages'))
  vi.mocked(invokeBridge).mockRejectedValueOnce(new Error('no output'))
  fireEvent.click(preview('Direct messages'))
  expect(await screen.findByRole('alert')).toHaveTextContent(/Check your output device/)
  fireEvent.click(preview('Direct messages'))
  await waitFor(() => expect(screen.queryByRole('alert')).toBeNull())
  vi.mocked(invokeBridge).mockRejectedValueOnce(new Error('storage full'))
  fireEvent.click(saveButton())
  expect(await screen.findByRole('alert')).toHaveTextContent('storage full')
  expect(toggle('Direct messages')).not.toBeChecked()
  fireEvent.click(saveButton())
  await screen.findByText('Changes saved')
  expect(invokeBridge).toHaveBeenLastCalledWith('save_notification_preferences', {
    preferences: { ...defaults, disabledSounds: ['directMessage'] },
  })
})

const radio: SoundPack = { id: 'radio', name: 'Radio', author: 'Mina', sounds: ['join', 'leave'] }

it('installs a pack at once, plays it in previews and uses it after saving', async () => {
  bridge(defaults)
  render(<NotificationSettings close={() => {}} />)
  await waitFor(() => expect(toggle('Do not disturb')).toBeEnabled())
  expect(screen.getByRole('radio', { name: /^Wood/ })).toBeChecked()
  expect(screen.queryByText('Plays the Wood sound')).toBeNull()

  const install = screen.getByRole('button', { name: 'Install a sound pack' })
  vi.mocked(invokeBridge).mockResolvedValueOnce(null)
  fireEvent.click(install)
  await waitFor(() => expect(install).toBeEnabled())
  expect(saveButton()).toBeDisabled()

  vi.mocked(invokeBridge).mockResolvedValueOnce(radio)
  fireEvent.click(install)
  expect(await screen.findByRole('radio', { name: /^Radio/ })).toBeChecked()
  screen.getByText('By Mina · 2 of 13 sounds')
  screen.getByText('Radio is installed. Listen below, then save to use it.')
  expect(screen.getAllByText('Plays the Wood sound')).toHaveLength(11)
  fireEvent.click(preview('Joined voice'))
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenLastCalledWith('preview_notification_sound', {
      cue: 'join',
      pack: 'radio',
    }),
  )
  fireEvent.click(saveButton())
  await screen.findByText('Changes saved')
  expect(invokeBridge).toHaveBeenLastCalledWith('save_notification_preferences', {
    preferences: { ...defaults, soundPack: 'radio' },
  })
})

it('says why a file can’t be installed', async () => {
  render(<NotificationSettings close={() => {}} />)
  await waitFor(() => expect(toggle('Do not disturb')).toBeEnabled())
  vi.mocked(invokeBridge).mockRejectedValueOnce({ message: 'Can’t install this file.' })
  fireEvent.click(screen.getByRole('button', { name: 'Install a sound pack' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('Can’t install this file.')
  expect(screen.getByRole('radio', { name: /^Wood/ })).toBeChecked()
})

it('asks before removing a pack, and goes back to Wood with nothing left to save', async () => {
  bridge({ ...defaults, soundPack: 'radio' }, [radio])
  render(<NotificationSettings close={() => {}} />)
  expect(await screen.findByRole('radio', { name: /^Radio/ })).toBeChecked()
  await waitFor(() => expect(toggle('Do not disturb')).toBeEnabled())
  const trash = () => screen.getByRole('button', { name: 'Remove Radio' })
  fireEvent.click(trash())
  screen.getByText('Remove Radio?')
  fireEvent.click(screen.getByRole('button', { name: 'Keep' }))
  expect(trash()).toHaveFocus()
  expect(invokeBridge).not.toHaveBeenCalledWith('remove_sound_pack', expect.anything())
  fireEvent.click(trash())
  fireEvent.click(screen.getByRole('button', { name: 'Remove' }))
  await screen.findByText('Radio is removed.')
  expect(invokeBridge).toHaveBeenLastCalledWith('remove_sound_pack', { pack: 'radio' })
  expect(screen.queryByRole('radio', { name: /^Radio/ })).toBeNull()
  expect(screen.getByRole('radio', { name: /^Wood/ })).toBeChecked()
  expect(screen.getByRole('button', { name: 'Install a sound pack' })).toHaveFocus()
  expect(saveButton()).toBeDisabled()
})
