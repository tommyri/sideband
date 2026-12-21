import { useEffect, useState } from 'react'
import { Plus } from 'lucide-react'
import type { LocalProfiles } from '../../lib/generated/LocalProfiles'
import { createProfile, localProfiles } from '../profile/managementApi'
import { ProfileImage } from '../profile/ProfileImage'
import { openSettings } from '../settings/navigation'
import { friendlyError, profileNameIssue } from '../onboarding/validation'
import { refreshServers } from '../../store/app-store'
import { Modal } from './HomeControls'

export function HomeProfiles({ close, create = false }: { close: () => void; create?: boolean }) {
  const [data, setData] = useState<LocalProfiles>()
  const [creating, setCreating] = useState(create)
  const [name, setName] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  useEffect(() => {
    let live = true
    void localProfiles().then(
      (list) => {
        if (live) setData(list)
      },
      (e) => {
        if (live) setError(friendlyError(e))
      },
    )
    return () => {
      live = false
    }
  }, [])
  function back() {
    if (creating && !create) {
      setCreating(false)
      setError('')
      setName('')
    } else close()
  }
  async function submit() {
    if (!data || busy) return
    setBusy(true)
    setError('')
    try {
      await createProfile(name.trim(), data)
      setName('')
      setCreating(false)
      const [updated] = await Promise.all([localProfiles(), refreshServers()])
      setData(updated)
    } catch (e) {
      setError(friendlyError(e))
    } finally {
      setBusy(false)
    }
  }
  const title = creating ? 'Create profile' : 'Your profiles'
  return (
    <Modal title={title} key={title} busy={busy} close={back}>
      {creating ? (
        <form
          onSubmit={(e) => {
            e.preventDefault()
            void submit()
          }}
        >
          <p>A separate profile starts with no server accounts. Your connections stay open.</p>
          <label>
            Profile name on your devices
            <input
              value={name}
              required
              maxLength={64}
              onChange={(e) => setName(e.target.value)}
              autoComplete="off"
            />
          </label>
          {name && profileNameIssue(name) && <p role="alert">{profileNameIssue(name)}</p>}
          <footer>
            <button type="button" className="button secondary" disabled={busy} onClick={back}>
              Cancel
            </button>
            <button
              className="button primary"
              disabled={busy || !data || !!profileNameIssue(name) || !name.trim()}
            >
              Create profile
            </button>
          </footer>
        </form>
      ) : (
        <>
          <p>Each profile has its own devices and backup.</p>
          {data?.profiles.map((p) => (
            <button
              className="home-choice home-profile"
              key={p.id}
              onClick={() => {
                close()
                openSettings('profile', { profileId: p.id, profileSection: 'device' })
              }}
            >
              <ProfileImage name={p.name} photo={p.photo} />
              <span>
                <strong>{p.name}</strong>
                <small>
                  {p.memberships.length || 'No'}{' '}
                  {p.memberships.length === 1 ? 'account' : 'accounts'}
                </small>
              </span>{' '}
              Devices and backup
            </button>
          ))}
          <footer>
            <button className="button primary" disabled={!data} onClick={() => setCreating(true)}>
              <Plus size={16} />
              Create profile
            </button>
            <button
              className="button secondary"
              onClick={() => {
                close()
                openSettings('profile', { profileSection: 'join' })
              }}
            >
              Use an existing profile
            </button>
            <button
              className="button secondary"
              onClick={() => {
                close()
                openSettings('profile', { profileSection: 'restore' })
              }}
            >
              Restore
            </button>
          </footer>
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </Modal>
  )
}
