import { invokeBridge } from '../../lib/tauri'
import type { LocalProfiles } from '../../lib/generated/LocalProfiles'

export const localProfiles = () => invokeBridge<LocalProfiles>('local_profiles')
export const removeLocalProfile = (profileId: string, name: string, revision: string) =>
  invokeBridge<void>('remove_local_profile', { profileId, name, revision })
