import { useEffect, useRef, useState } from 'react'
import { friendlyError } from '../onboarding/validation'
import { getProfileDetails, saveProfileDetails, type ProfileDetails } from './details'
import { ProfileImage } from './ProfileImage'
import type { ProfileEdits } from './useProfileEdits'
import './profile-editor.css'

type Props = {
  name: string
  edits: ProfileEdits
  focusName?: boolean
  profileId?: string
  devicesLabel?: string
  onBack?: () => void
  onSaved?: () => void
}

export function ProfileEditor({
  name,
  edits,
  focusName,
  profileId = 'primary',
  devicesLabel = 'On this computer',
  onBack,
  onSaved,
}: Props) {
  const {
    saved,
    setSaved,
    value,
    busy,
    error,
    notice,
    edit,
    pick,
    save,
    action,
    dirty,
    setProfileId,
  } = edits
  const [loadError, setLoadError] = useState('')
  const [review, setReview] = useState(false)
  const fileInput = useRef<HTMLInputElement>(null)
  const nameInput = useRef<HTMLInputElement>(null)
  const heading = useRef<HTMLHeadingElement>(null)
  const loaded = !!saved && edits.profileId === profileId
  useEffect(() => {
    if (loaded) return
    let current = true
    void getProfileDetails(profileId)
      .then(async (details) => {
        if (!current) return
        if (!details) throw new Error('Open this profile again.')
        const ask = !!details.photo && details.photoRevision == null
        // Mark the prompt as seen before showing it. Even closing Settings
        // or quitting here must leave the existing photo private.
        const opened = ask ? await saveProfileDetails(profileId, details, 'keepPrivate') : details
        if (!current) return
        setReview(ask)
        setSaved(opened)
        setProfileId(profileId)
      })
      .catch((e) => {
        if (current) setLoadError(friendlyError(e))
      })
    return () => {
      current = false
    }
  }, [loaded, profileId, setProfileId, setSaved])

  useEffect(() => {
    if (loaded && focusName && !review && !edits.result) nameInput.current?.focus()
    else heading.current?.focus()
  }, [focusName, loaded, review, edits.result])

  if (loadError) return <p role="alert">{loadError}</p>
  if (!loaded || !value) return <p role="status">Opening profile…</p>
  const display = value.name.trim() || saved.name || name
  const privatePhoto = !!saved.photo && !saved.photoRevision && !action
  const removing = action === 'remove'
  const failed = saved.delivery?.some((entry) => entry.status === 'failed')
  const back = () => {
    edits.reset()
    onBack?.()
  }
  const commit = async (publish = false) => {
    if (await save(publish ? 'publish' : action)) {
      setReview(false)
      onSaved?.()
    }
  }
  const choose = () => fileInput.current?.click()
  return (
    <form
      className="profile-editor"
      onSubmit={(event) => {
        event.preventDefault()
        if (!review && !edits.result && dirty) void commit()
      }}
    >
      <input
        hidden
        ref={fileInput}
        type="file"
        accept="image/png,image/jpeg,image/webp"
        aria-label="Profile photo file"
        onChange={(event) => {
          const file = event.target.files?.[0]
          event.target.value = ''
          if (file)
            void pick(file).then((ok) => {
              if (ok) setReview(false)
            })
        }}
      />
      <h2 tabIndex={-1} ref={heading}>
        {review ? 'Share your existing photo?' : edits.result ? 'Profile saved' : 'Edit profile'}
      </h2>
      {review ? (
        <fieldset disabled={busy} className="photo-review">
          <p>
            You chose this photo when it was private. Sideband will keep it private unless you
            choose to share it.
          </p>
          <div className="photo-row">
            <ProfileImage name={display} photo={value.photo} />
            <div>
              <strong>{display}</strong>
              <p>Visible only to you</p>
            </div>
          </div>
          <p className="photo-audience">
            If you share it, members of every server you connect to as {display} will see this
            photo, including servers you join later.
          </p>
          <div className="photo-choice">
            <button type="button" className="button primary" onClick={() => void commit(true)}>
              Use everywhere
            </button>
            <button type="button" className="button secondary" onClick={choose}>
              Choose another…
            </button>
            <button type="button" className="button secondary" onClick={() => setReview(false)}>
              Keep initials
            </button>
          </div>
          <p>You can change this later in Edit profile.</p>
        </fieldset>
      ) : edits.result ? (
        <fieldset disabled={busy} className="photo-results">
          <PhotoResults saved={saved} />
          <footer>
            <button
              className={failed ? 'button secondary' : 'button primary'}
              type="button"
              onClick={back}
            >
              Done
            </button>
            {failed && (
              <button className="button primary" type="button" onClick={() => void edits.retry()}>
                Try again
              </button>
            )}
          </footer>
        </fieldset>
      ) : (
        <fieldset disabled={busy}>
          <p>
            {saved.name} · {devicesLabel || 'On this computer'}
          </p>
          <div className="photo-row">
            <ProfileImage name={display} photo={value.photo} />
            {removing ? (
              <span>Your initials will replace this photo.</span>
            ) : action ? (
              <span>New profile photo</span>
            ) : (
              <div>
                {privatePhoto && <p>Private photo · Members see initials</p>}
                <div className="photo-change">
                  {privatePhoto && (
                    <button
                      className="button secondary"
                      type="button"
                      onClick={() => edit({}, 'publish')}
                    >
                      Share photo…
                    </button>
                  )}
                  <button className="button secondary" type="button" onClick={choose}>
                    {privatePhoto
                      ? 'Choose another…'
                      : value.photo
                        ? 'Change photo…'
                        : 'Choose photo…'}
                  </button>
                  {value.photo && !privatePhoto && (
                    <button
                      type="button"
                      className="button secondary"
                      onClick={() => edit({ photo: null }, 'remove')}
                    >
                      Remove photo
                    </button>
                  )}
                </div>
              </div>
            )}
          </div>
          <label>
            Profile name
            <input
              value={value.name}
              ref={nameInput}
              required
              maxLength={64}
              onChange={(e) => edit({ name: e.target.value })}
            />
          </label>
          {privatePhoto ? (
            <div className="photo-note">
              <b>Your photo stays private</b>
              <p>
                You won’t be asked again. Choose Share photo to use it on every server you join as{' '}
                {display}.
              </p>
            </div>
          ) : removing ? (
            <div className="photo-note warning">
              <b>Remove from all servers</b>
              <p>
                Connected servers will show your initials when you save. Others may still show your
                photo until you reconnect.
              </p>
            </div>
          ) : (
            <div className="photo-note">
              <b>Who can see your photo?</b>
              <p>
                Members of every server you join as {display} can see it. Connected servers update
                when you save. Others update when you reconnect.
              </p>
            </div>
          )}
          <footer>
            <button
              type="button"
              className="button secondary"
              onClick={action ? edits.cancelPhoto : back}
            >
              Cancel
            </button>
            <button
              className={removing ? 'button primary warning' : 'button primary'}
              disabled={!dirty || !value.name.trim()}
            >
              {removing ? 'Remove photo' : 'Save profile'}
            </button>
          </footer>
        </fieldset>
      )}
      {error ? <p role="alert">{error}</p> : notice && <p role="status">{notice}</p>}
    </form>
  )
}

function PhotoResults({ saved }: { saved: ProfileDetails }) {
  const { name, photo, delivery = [] } = saved
  const ordered = [...delivery].sort(
    (a, b) => Number(a.status === 'offline') - Number(b.status === 'offline'),
  )
  return (
    <>
      <p>
        {name} · {photo ? 'Profile photo' : 'Initials'}
      </p>
      <div className="photo-row">
        <ProfileImage name={name} photo={photo} />
        <div>
          <strong>{photo ? 'One photo across all servers' : 'Using initials'}</strong>
          <p>Applies only to {name}.</p>
        </div>
      </div>
      {ordered.map((server, index) => {
        const label = server.name
        const key = label + index
        if (server.status === 'offline')
          return (
            <div key={key} className="photo-offline">
              <b>{label} · Offline</b>
              <p>
                {photo
                  ? `Your latest photo will appear there the next time you connect as ${name}.`
                  : 'Your previous photo may still be visible there. It will be removed when you next connect.'}
              </p>
            </div>
          )
        if (server.status === 'failed')
          return (
            <div key={key} className="photo-note warning">
              <b>{label} couldn’t update</b>
              <p>Members may still see the previous photo. Try again or reconnect to {label}.</p>
            </div>
          )
        return (
          <div key={key} className="photo-note">
            <b>{label} updated</b>
            <p>Members now see your {photo ? 'profile photo' : 'initials'}.</p>
          </div>
        )
      })}
    </>
  )
}
