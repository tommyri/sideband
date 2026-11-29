import { create } from 'zustand'
import { invokeBridge } from '../../lib/tauri'

export type ProfileDetails = { name: string; photo: string | null }
export const useProfileDetails = create<{ profile: ProfileDetails | null }>(() => ({
  profile: null,
}))
let revision = 0

export function getProfileDetails(profileId?: string) {
  return invokeBridge<ProfileDetails | null>(
    'get_profile_details',
    profileId ? { profileId } : undefined,
  )
}

export async function refreshProfileDetails() {
  const request = ++revision
  const profile = await getProfileDetails()
  if (revision === request) useProfileDetails.setState({ profile })
  return profile
}

export async function saveProfileDetails(name: string, photo: string | null) {
  const profile = await invokeBridge<ProfileDetails>('edit_local_profile', { name, photo })
  ++revision
  useProfileDetails.setState({ profile })
  return profile
}
