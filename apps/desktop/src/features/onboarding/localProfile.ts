import { invokeBridge } from '../../lib/tauri'
import { queueBackupReminder } from '../profile/backup/reminder'
import { refreshProfileDetails } from '../profile/details'

export const getLocalProfile = () => invokeBridge<string | null>('get_local_profile')
export async function createLocalProfile(name: string) {
  const created = await invokeBridge<string>('create_local_profile', { name })
  queueBackupReminder()
  void refreshProfileDetails().catch(() => {})
  return created
}

export function suggestedUsername(name: string | null | undefined): string {
  const candidate = name?.trim().toLowerCase() ?? ''
  return /^[a-z0-9_.]{3,32}$/.test(candidate) ? candidate : ''
}
