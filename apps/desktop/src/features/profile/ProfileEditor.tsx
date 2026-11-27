import { useEffect, useRef, useState } from 'react'
import { friendlyError } from '../onboarding/validation'
import { refreshProfileDetails, saveProfileDetails, type ProfileDetails } from './details'
import { ProfileImage } from './ProfileImage'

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

export function ProfileEditor({
  name,
  onSaved,
}: {
  name: string
  onSaved: (name: string) => void
}) {
  const [saved, setSaved] = useState<ProfileDetails | null>(null)
  const [draft, setDraft] = useState(name)
  const [photo, setPhoto] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const fileInput = useRef<HTMLInputElement>(null)
  useEffect(() => {
    let current = true
    void refreshProfileDetails()
      .then((details) => {
        if (!current || !details) return
        setSaved(details)
        setDraft(details.name)
        setPhoto(details.photo)
      })
      .catch((e) => {
        if (current) setError(friendlyError(e))
      })
    return () => {
      current = false
    }
  }, [])
  async function pick(file: File) {
    setBusy(true)
    setNotice('')
    setError('')
    try {
      setPhoto(await readPhoto(file))
    } catch (e) {
      setError(friendlyError(e))
    } finally {
      setBusy(false)
    }
  }
  return (
    <form
      className="profile-editor"
      onSubmit={async (event) => {
        event.preventDefault()
        if (!saved || busy) return
        if (draft.trim() === saved.name && photo === saved.photo) {
          setDraft(saved.name)
          return
        }
        setBusy(true)
        setNotice('')
        setError('')
        try {
          const result = await saveProfileDetails(draft.trim(), photo)
          setSaved(result)
          setDraft(result.name)
          onSaved(result.name)
          setNotice('Profile saved.')
        } catch (e) {
          setError(friendlyError(e))
        } finally {
          setBusy(false)
        }
      }}
    >
      <fieldset disabled={!saved || busy}>
        <legend className="sr-only">Edit your profile</legend>
        <div className="profile-photo-field">
          <ProfileImage name={draft || name} photo={photo} />
          <div className="profile-photo-controls">
            <strong>Profile photo</strong>
            <div className="settings-actions">
              <input
                hidden
                ref={fileInput}
                type="file"
                accept="image/png,image/jpeg,image/webp"
                aria-label="Profile photo file"
                onChange={(e) => {
                  const file = e.target.files?.[0]
                  e.target.value = ''
                  if (file) void pick(file)
                }}
              />
              <button
                type="button"
                className="button secondary"
                onClick={() => fileInput.current?.click()}
              >
                {photo ? 'Change photo' : 'Choose photo'}
              </button>
              {photo && (
                <button
                  type="button"
                  className="button secondary"
                  onClick={() => {
                    setPhoto(null)
                    setNotice('')
                    setError('')
                  }}
                >
                  Remove photo
                </button>
              )}
            </div>
          </div>
        </div>
        <div className="profile-name-field">
          <label>
            Profile name
            <input
              value={draft}
              required
              maxLength={64}
              onChange={(e) => {
                setDraft(e.target.value)
                setNotice('')
                setError('')
              }}
            />
          </label>
          <button className="button primary" disabled={!draft.trim()}>
            Save profile
          </button>
        </div>
      </fieldset>
      {error ? <p role="alert">{error}</p> : <p role="status">{notice}</p>}
    </form>
  )
}
