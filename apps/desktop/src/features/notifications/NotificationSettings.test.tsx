import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { NotificationSettings } from './NotificationSettings'
import { useAppStore } from '../../store/app-store'
import { useVoiceStore } from '../voice/store'
import type { ServerView } from '../../lib/generated/ServerView'
import { defaults, silencedBy, soundGroups } from './model'
import { invokeBridge } from '../../lib/tauri'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'notification_preferences'
      ? { preferences: structuredClone(defaults), volumeOff: false }
      : undefined,
  )
})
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
  expect(invokeBridge).toHaveBeenCalledTimes(1)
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
  expect(sounds).toHaveLength(10)
  for (const [key, label] of sounds) {
    const control = toggle(label)
    expect(control).toBeChecked()
    fireEvent.click(control)
    expect(control).not.toBeChecked()
    fireEvent.click(preview(label))
    expect(invokeBridge).toHaveBeenLastCalledWith('preview_notification_sound', { cue: key })
    await waitFor(() => expect(preview(label)).toHaveAttribute('aria-busy', 'false'))
    expect(control).not.toBeChecked()
  }
  expect(invokeBridge).toHaveBeenCalledTimes(11)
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

it('keeps previews quiet until Do not disturb is cleared and saved', async () => {
  vi.mocked(invokeBridge).mockResolvedValueOnce({
    preferences: { ...defaults, dnd: true, disabledSounds: ['mention'] },
    volumeOff: false,
  })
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
  vi.mocked(invokeBridge).mockResolvedValueOnce({ preferences: defaults, volumeOff: true })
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
