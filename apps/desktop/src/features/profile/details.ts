import { create } from 'zustand'
import { invokeBridge } from '../../lib/tauri'

export type Delivery = { name: string; status: 'offline' | 'updated' | 'failed' }
export type PhotoAction = 'publish' | 'remove' | 'keepPrivate'
export type ProfileDetails = {
  name: string
  photo: string | null
  editorRevision?: string
  photoRevision?: number | null
  delivery?: Delivery[]
}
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

export async function saveProfileDetails(
  profileId: string,
  draft: ProfileDetails,
  photoAction?: PhotoAction,
) {
  const profile = await invokeBridge<ProfileDetails>('edit_local_profile', {
    profileId,
    editorRevision: draft.editorRevision,
    name: draft.name.trim(),
    photo: draft.photo,
    photoAction,
  })
  if (profileId === 'primary') {
    ++revision
    useProfileDetails.setState({ profile })
  } else {
    // Refresh the default slot separately. Its identity can differ from
    // the account being edited on this server.
    void refreshProfileDetails().catch(() => {})
  }
  return profile
}

export function retryPhoto(profileId: string, editorRevision?: string) {
  return invokeBridge<Delivery[]>('retry_profile_photo', { profileId, editorRevision })
}

export function loadMemberPhoto(source: { serverId: string; memberId: string; avatarId: string }) {
  return invokeBridge<string>('load_member_photo', source)
}
