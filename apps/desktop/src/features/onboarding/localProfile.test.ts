import { afterEach, expect, it, vi } from 'vitest'
import { invokeBridge } from '../../lib/tauri'
import { clearBackupReminder, useBackupReminder } from '../profile/backup/reminder'
import { useProfileDetails } from '../profile/details'
import { createLocalProfile } from './localProfile'
import { accountErrors } from './validation'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))

afterEach(() => {
  vi.resetAllMocks()
  clearBackupReminder()
  useProfileDetails.setState({ profile: null })
})

it.each(['', 'ab', 'a'.repeat(33)])(
  'requires a valid username even with a filled invite (%s)',
  (name) => {
    expect(accountErrors(name, true, 'invitation', 'Night Shift')).toEqual({
      username: expect.any(String),
    })
  },
)

it('preserves the profile name on a keyring retry and queues backup only after creation', async () => {
  const name = '海 · Åse'
  const denied = { code: 'profile_cancelled' }
  const bridge = vi
    .mocked(invokeBridge)
    .mockRejectedValueOnce(denied)
    .mockResolvedValueOnce(name)
    .mockResolvedValueOnce({ name, photo: null })

  await expect(createLocalProfile(name)).rejects.toBe(denied)
  expect(bridge).toHaveBeenCalledExactlyOnceWith('create_local_profile', { name })
  expect(useBackupReminder.getState().waiting).toBe(false)

  await expect(createLocalProfile(name)).resolves.toBe(name)
  expect(bridge).toHaveBeenNthCalledWith(2, 'create_local_profile', { name })
  expect(useProfileDetails.getState().profile?.name).toBe(name)
  expect(useBackupReminder.getState()).toMatchObject({ waiting: true, conversation: null })
})
