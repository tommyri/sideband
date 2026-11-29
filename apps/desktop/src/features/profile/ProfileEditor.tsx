import { useEffect, useRef, useState } from 'react'
import { friendlyError } from '../onboarding/validation'
import { refreshProfileDetails } from './details'
import { ProfileImage } from './ProfileImage'
import type { ProfileEdits } from './useProfileEdits'

export function ProfileEditor({
  name,
  edits,
  focusName,
}: {
  name: string
  edits: ProfileEdits
  focusName?: boolean
}) {
  const { saved, setSaved, value, busy, error, notice, edit, pick, save } = edits
  const [loadError, setLoadError] = useState('')
  const fileInput = useRef<HTMLInputElement>(null)
  const nameInput = useRef<HTMLInputElement>(null)
  const photo = value?.photo
  useEffect(() => {
    if (saved) return
    let current = true
    void refreshProfileDetails()
      .then((details) => {
        if (current) setSaved(details)
      })
      .catch((e) => {
        if (current) setLoadError(friendlyError(e))
      })
    return () => {
      current = false
    }
  }, [saved, setSaved])
  const loaded = saved !== null
  useEffect(() => {
    if (focusName && loaded) nameInput.current?.focus()
  }, [focusName, loaded])
  return (
    <form
      className="profile-editor"
      onSubmit={(event) => {
        event.preventDefault()
        void save()
      }}
    >
      <fieldset disabled={!value || busy}>
        <legend className="sr-only">Edit your profile</legend>
        <div className="profile-photo-field">
          <ProfileImage name={value?.name || name} photo={photo} />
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
                    edit({ photo: null })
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
              value={value?.name ?? name}
              ref={nameInput}
              required
              maxLength={64}
              onChange={(e) => {
                edit({ name: e.target.value })
              }}
            />
          </label>
          <button className="button primary" disabled={!value?.name.trim()}>
            Save profile
          </button>
        </div>
      </fieldset>
      {error || loadError ? (
        <p role="alert">{error || loadError}</p>
      ) : (
        <p role="status">{notice}</p>
      )}
    </form>
  )
}
