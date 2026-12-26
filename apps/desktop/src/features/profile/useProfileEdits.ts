import { useState } from 'react'
import { friendlyError } from '../onboarding/validation'
import { retryPhoto, saveProfileDetails, type PhotoAction, type ProfileDetails } from './details'

// `ss_core::photo` has the same limits: 512 px, and 144 KiB before base64.
const photoSide = 512
const photoLength = 'data:image/jpeg;base64,'.length + 192 * 1024

async function readPhoto(file: File) {
  if (
    !['image/jpeg', 'image/png', 'image/webp'].includes(file.type) ||
    file.size > 8 * 1024 * 1024
  ) {
    throw new Error('Choose a JPG, PNG or WebP image under 8 MB.')
  }
  const url = URL.createObjectURL(file)
  try {
    const image = new Image()
    image.src = url
    try {
      await image.decode()
    } catch {
      throw new Error('Could not open this photo.')
    }
    const size = Math.min(image.naturalWidth, image.naturalHeight)
    const side = Math.min(size, photoSide)
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = side
    const context = canvas.getContext('2d')
    if (!context || !size) throw new Error('Could not open this photo.')
    context.fillStyle = '#202832'
    context.fillRect(0, 0, side, side)
    context.drawImage(
      image,
      (image.naturalWidth - size) / 2,
      (image.naturalHeight - size) / 2,
      size,
      size,
      0,
      0,
      side,
      side,
    )
    let photo = ''
    // Only a very detailed photo needs more than the first quality.
    for (const quality of [0.85, 0.7, 0.5]) {
      photo = canvas.toDataURL('image/jpeg', quality)
      if (photo.length <= photoLength) break
    }
    return photo
  } finally {
    URL.revokeObjectURL(url)
  }
}

// One draft belongs to the open Settings window, including visits to other pages.
export function useProfileEdits() {
  const [saved, setSaved] = useState<ProfileDetails | null>(null)
  const [draft, setDraft] = useState<ProfileDetails | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [profileId, setProfileId] = useState<string>()
  const [action, setAction] = useState<PhotoAction>()
  const [result, setResult] = useState(false)
  const [notice, setNotice] = useState('')
  const value = draft ?? saved
  const dirty = !!(action || (draft && saved && draft.name !== saved.name))

  function reset() {
    setSaved(null)
    setProfileId(undefined)
    setDraft(null)
    setAction(undefined)
    setResult(false)
    setNotice('')
    setError('')
  }

  function edit(change: Partial<ProfileDetails>, next?: PhotoAction) {
    if (!saved) return
    setDraft((current) => ({ ...(current ?? saved), ...change }))
    if (next) setAction(next)
    setNotice('')
    setError('')
  }
  function cancelPhoto() {
    setAction(undefined)
    edit({ photo: saved?.photo ?? null })
  }

  async function pick(file: File) {
    setBusy(true)
    setNotice('')
    setError('')
    try {
      edit({ photo: await readPhoto(file) }, 'publish')
      return true
    } catch (e) {
      setError(friendlyError(e))
      return false
    } finally {
      setBusy(false)
    }
  }
  async function save(choice = action) {
    if (!saved || !value || !profileId || busy || !value.name.trim()) return false
    setBusy(true)
    setNotice('')
    setError('')
    try {
      const profile = await saveProfileDetails(profileId, value, choice)
      setSaved(profile)
      setDraft(null)
      setAction(undefined)
      setResult(choice === 'publish' || choice === 'remove')
      if (!choice) setNotice('Profile saved.')
      return true
    } catch (e) {
      setError(friendlyError(e))
      return false
    } finally {
      setBusy(false)
    }
  }
  async function retry() {
    if (!saved || !profileId || busy) return
    setBusy(true)
    setError('')
    try {
      const delivery = await retryPhoto(profileId, saved.editorRevision)
      setSaved({ ...saved, delivery })
    } catch (e) {
      setError(friendlyError(e))
    } finally {
      setBusy(false)
    }
  }
  return {
    saved,
    setSaved,
    value,
    dirty,
    busy,
    error,
    notice,
    edit,
    pick,
    save,
    result,
    retry,
    action,
    cancelPhoto,
    profileId,
    setProfileId,
    reset,
  }
}
export type ProfileEdits = ReturnType<typeof useProfileEdits>
