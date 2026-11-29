import { useState } from 'react'
import { friendlyError } from '../onboarding/validation'
import { saveProfileDetails, type ProfileDetails } from './details'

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
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = 128
    const context = canvas.getContext('2d')
    if (!context || !size) throw new Error('Could not open this photo.')
    context.fillStyle = '#202832'
    context.fillRect(0, 0, 128, 128)
    context.drawImage(
      image,
      (image.naturalWidth - size) / 2,
      (image.naturalHeight - size) / 2,
      size,
      size,
      0,
      0,
      128,
      128,
    )
    return canvas.toDataURL('image/jpeg', 0.85)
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
  const [notice, setNotice] = useState('')
  const value = draft ?? saved
  const dirty = !!(draft && saved && (draft.name !== saved.name || draft.photo !== saved.photo))

  function edit(change: Partial<ProfileDetails>) {
    if (!saved) return
    setDraft((current) => ({ ...(current ?? saved), ...change }))
    setNotice('')
    setError('')
  }
  async function pick(file: File) {
    setBusy(true)
    setNotice('')
    setError('')
    try {
      edit({ photo: await readPhoto(file) })
    } catch (e) {
      setError(friendlyError(e))
    } finally {
      setBusy(false)
    }
  }
  async function save() {
    if (!saved || !draft || busy || !draft.name.trim()) return
    if (draft.name.trim() === saved.name && draft.photo === saved.photo) {
      setDraft(null)
      return
    }
    setBusy(true)
    setNotice('')
    setError('')
    try {
      const result = await saveProfileDetails(draft.name.trim(), draft.photo)
      setSaved(result)
      setDraft(null)
      setNotice('Profile saved.')
    } catch (e) {
      setError(friendlyError(e))
    } finally {
      setBusy(false)
    }
  }
  return { saved, setSaved, value, dirty, busy, error, notice, edit, pick, save }
}
export type ProfileEdits = ReturnType<typeof useProfileEdits>
