import { useEffect, useRef, useState } from 'react'
import { Check, ChevronRight, X } from 'lucide-react'
import type { ServerSummary } from '../../lib/bindings'
import type { ProfileChoices } from '../../lib/generated/ProfileChoices'
import type { ProfileChoice } from '../../lib/generated/ProfileChoice'
import { getSnapshot } from '../../lib/api'
import { useAppStore } from '../../store/app-store'
import { ProfileImage } from '../profile/ProfileImage'
import { getServerProfiles, setServerDefault } from './server-profile-api'
import { friendlyError } from './validation'
import './server-profiles.css'
import { serverName } from '../../lib/serverName'

export function ProfileRows({
  profiles,
  server,
  selected,
  disabled,
  choose,
}: {
  profiles: ProfileChoice[]
  server: string
  selected?: string | null
  disabled: boolean
  choose: (profile: ProfileChoice) => void
}) {
  return (
    <div className="server-profile-rows">
      {profiles.map((profile) => (
        <button
          key={profile.id}
          type="button"
          disabled={disabled}
          data-selected={profile.id === selected || undefined}
          onClick={() => choose(profile)}
        >
          <ProfileImage name={profile.name} photo={profile.photo} />
          <span>
            <strong>{profile.name}</strong>
            <small>
              {profile.username ? `@${profile.username} on ${server}` : `New to ${server}`}
            </small>
          </span>
          {profile.id === selected ? (
            <Check aria-label="Current default" size={18} />
          ) : (
            <ChevronRight aria-hidden="true" size={18} />
          )}
        </button>
      ))}
    </div>
  )
}

export function DefaultProfileDialog({
  server,
  close,
}: {
  server: ServerSummary
  close: () => void
}) {
  const ref = useRef<HTMLDialogElement>(null)
  const [choices, setChoices] = useState<ProfileChoices>()
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const { host, port } = server
  useEffect(() => {
    const modal = ref.current
    const focus = document.activeElement
    modal?.showModal()
    let live = true
    void getServerProfiles({ host, port })
      .then((data) => {
        if (live) setChoices(data)
      })
      .catch((e) => {
        if (live) setError(friendlyError(e))
      })
    return () => {
      live = false
      modal?.close()
      if (focus instanceof HTMLElement && focus.isConnected) focus.focus()
    }
  }, [host, port]) // Address is the preference key.
  async function select(id: string | null) {
    if (!choices || busy) return
    setBusy(true)
    setError('')
    try {
      await setServerDefault(server.id, id, choices.revision)
      useAppStore.getState().hydrate((await getSnapshot()).servers)
      close()
    } catch (e) {
      setError(friendlyError(e))
      await getServerProfiles(server)
        .then(setChoices)
        .catch(() => {})
    } finally {
      setBusy(false)
    }
  }
  const members = choices?.profiles.filter((p) => p.username)
  return (
    <dialog
      className="profile-default-dialog"
      data-rows={choices ? (members?.length ?? 0) + Number(choices.unavailable) : undefined}
      ref={ref}
      aria-labelledby="profile-default-title"
      onCancel={(e) => {
        e.preventDefault()
        if (!busy) close()
      }}
    >
      <header>
        <div>
          <h2 id="profile-default-title">Default profile</h2>
          <p>
            {serverName(server)} · {server.id}
          </p>
        </div>
        <button
          type="button"
          className="join-close"
          aria-label="Close"
          disabled={busy}
          onClick={close}
        >
          <X size={18} />
        </button>
      </header>
      <section>
        {choices ? (
          <>
            {(choices.profiles.length > 0 || choices.unavailable) && (
              <p>
                {choices.conflict
                  ? 'Your computers remembered different profiles. Choose a default for your paired devices, or ask each time.'
                  : `Choose who to connect as on your paired devices. This takes effect the next time you connect to ${serverName(server)}.`}
              </p>
            )}
            {choices.unavailable && (
              <div className="unavailable-profile">
                <strong>{choices.unavailableName}</strong>
                <small>Unavailable on this computer</small>
              </div>
            )}
            <ProfileRows
              profiles={members ?? []}
              server={serverName(server)}
              selected={choices.defaultId}
              disabled={busy}
              choose={(p) => void select(p.id)}
            />
            {(!!members?.length || choices.unavailable) && (
              <button
                type="button"
                className="ask-each-time"
                data-selected={
                  (!choices.defaultId && !choices.conflict && !choices.unavailable) || undefined
                }
                disabled={busy}
                onClick={() => void select(null)}
              >
                Ask each time
                {!choices.defaultId && !choices.conflict && !choices.unavailable ? (
                  <Check size={18} aria-label="Current default" />
                ) : (
                  <ChevronRight size={18} />
                )}
              </button>
            )}
            {!members?.length && !choices.unavailable && (
              <p>
                {!choices.profiles.length
                  ? 'There are no Sideband profiles on this computer.'
                  : 'No saved memberships on this computer.'}
              </p>
            )}
          </>
        ) : (
          !error && <p role="status">Loading profiles…</p>
        )}
        {error && <p role="alert">{error}</p>}
      </section>
    </dialog>
  )
}
