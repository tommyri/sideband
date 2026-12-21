import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import type { LocalProfile } from '../../../lib/generated/LocalProfile'
import type { ServerSummary } from '../../../lib/bindings'
import { refreshServers, useAppStore } from '../../../store/app-store'
import { handle } from '../../home/accounts'
import { useServerActions } from '../../home/ServerActions'
import { friendlyError } from '../../onboarding/validation'
import { closeSettings, requestSettingsLeave } from '../../settings/navigation'
import { refreshProfileDetails } from '../details'
import { localProfiles } from '../managementApi'
import { clearBackupReminder } from '../backup/reminder'
import { ProfileBackup } from '../ProfileBackup'
import { TaskHeadingLevel } from '../headingLevel'
import { DevicePairing, ExistingProfile } from './DevicePairing'

type Props = {
  initial: 'join' | 'restore' | 'pair'
  profile?: LocalProfile
  invitation?: string
  close: () => void
  onRestored?: (name: string) => void
  destination?: string
}

function Account({
  server,
  profileId,
  onEnter,
}: {
  server: ServerSummary
  profileId: string
  onEnter: () => void
}) {
  const member = server.profileSelection?.memberships.find((m) => m.profileId === profileId)
  const { connectAs, busy, overlays } = useServerActions({
    server,
    index: 0,
    startup: () => {},
    announce: () => {},
    onEnter,
  })
  if (!member) return null
  const status = server.status.kind
  const account = handle(member)
  return (
    <>
      <div className="pair-row">
        <span className="pair-mark" aria-hidden="true">
          {Array.from(server.label)[0]}
        </span>
        <div>
          <strong>{server.localName || server.label}</strong>
          <small>{account}</small>
        </div>
        <button
          className="button secondary"
          disabled={busy || !['disconnected', 'failed', 'connected'].includes(status)}
          onClick={() => connectAs(member)}
        >
          {busy ? 'Connecting…' : 'Connect as ' + account}
        </button>
      </div>
      {overlays}
    </>
  )
}

export function PairingDialog({
  initial,
  profile,
  invitation,
  close,
  onRestored,
  destination,
}: Props) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [mode, setMode] = useState<'pair' | 'join' | 'restore' | 'backup'>(initial)
  const [installing, setInstalling] = useState(false)
  const [duplicate, setDuplicate] = useState(false)
  const [result, setResult] = useState<{ name: string; device?: string; id?: string }>()
  const [error, setError] = useState('')
  const servers = useAppStore((s) => s.servers)
  const before = useRef<Promise<string[] | null> | null>(null)
  useEffect(() => {
    if (!profile && !onRestored)
      before.current = localProfiles()
        .then((r) => r.profiles.map((p) => p.id))
        .catch(() => null)
  }, [profile, onRestored])
  useLayoutEffect(() => {
    const el = dialog.current!
    const previous = document.activeElement
    el.showModal()
    let last = ''
    function focus() {
      const h = el.querySelector<HTMLElement>('h2')
      if (!h || h.innerText === last) return
      last = h.innerText
      el.scrollTop = 0
      h.tabIndex = -1
      h.focus()
    }
    focus()
    const observer = new MutationObserver(focus)
    observer.observe(el, { subtree: true, childList: true, characterData: true })
    return () => {
      observer.disconnect()
      el.close()
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus()
    }
  }, [])
  function leave(id: string | null) {
    if (!dialog.current) return
    close()
    closeSettings()
    useAppStore.getState().selectServer(id)
  }
  async function installed(name: string, device?: string) {
    setResult({ name, device })
    void refreshProfileDetails().catch(() => {})
    try {
      await refreshServers()
      if (!dialog.current) return
      if (onRestored) {
        onRestored(name)
        return
      }
      const previous = await before.current
      const { profiles } = await localProfiles()
      // Names can collide. Offer only the slot installed during this visit.
      const added = profiles.filter((p) => previous && !previous.includes(p.id))
      if (added.length === 1 && added[0]?.name === name) {
        if (added[0].id === 'primary') clearBackupReminder()
        setResult({ name, device, id: added[0].id })
      } else setError('Open Home to choose your profile and connect to a server.')
    } catch (e) {
      setError(friendlyError(e))
    }
  }
  const profileId = result?.id
  const available = servers.filter(
    (server) =>
      profileId && server.profileSelection?.memberships.some((m) => m.profileId === profileId),
  )
  const restore = mode === 'restore'
  const title = result
    ? restore
      ? 'Profile restored'
      : 'Setup complete'
    : mode === 'backup'
      ? 'Settings / Manage backup'
      : profile
        ? 'Settings / Profile and devices'
        : restore
          ? 'Profile recovery'
          : 'Use an existing profile'
  const cancel = () => {
    if (!installing) requestSettingsLeave(close)
  }
  return createPortal(
    <dialog
      className="pair-dialog"
      ref={dialog}
      aria-label={destination || title}
      onCancel={(e) => {
        if (e.target !== e.currentTarget) return
        e.preventDefault()
        e.stopPropagation()
        cancel()
      }}
    >
      <header>
        <img src="/brand/sideband-mark.svg" width="22" height="22" alt="" />
        <strong>Sideband</strong>
        <span>{destination || title}</span>
        {profile && <strong>{profile.name}</strong>}
      </header>
      <div className="pair-content">
        <TaskHeadingLevel.Provider value={2}>
          {duplicate ? (
            <ExistingProfile onHome={() => leave(null)} />
          ) : result ? (
            <>
              <h2>
                {result.name} is ready on {result.device || 'this computer'}
              </h2>
              <p>
                {restore
                  ? 'Your backup restored your profile. New changes won’t sync automatically.'
                  : 'Your usernames and roles are the same as on your other computer.'}{' '}
                {available.length
                  ? 'Choose a server to connect now.'
                  : profileId
                    ? 'Go to Home to join a server.'
                    : ''}
              </p>
              {error && <p role="alert">{error}</p>}
              {profileId &&
                available.map((server) => (
                  <Account
                    key={server.id}
                    server={server}
                    profileId={profileId}
                    onEnter={() => leave(server.id)}
                  />
                ))}
              <button className="button secondary pair-home" onClick={() => leave(null)}>
                Go to Home
              </button>
              {!!available.length && (
                <p className="pair-note">
                  Connecting opens the server. You choose when to join voice.
                </p>
              )}
            </>
          ) : mode === 'backup' || restore ? (
            <ProfileBackup
              initialMode={restore ? 'restore' : 'backup'}
              profileId={profile?.id}
              transfer={profile}
              onDuplicate={() => setDuplicate(true)}
              manage
              onInstalling={setInstalling}
              onDone={(name) => void installed(name)}
              onCancel={mode === initial || profile ? close : () => setMode(initial)}
            />
          ) : (
            <DevicePairing
              profile={profile}
              invitation={invitation}
              onInstalling={setInstalling}
              onLinked={(name, device) => void installed(name, device)}
              onBackup={() => setMode(profile ? 'backup' : 'restore')}
              onHome={() => leave(null)}
              onClose={close}
            />
          )}
        </TaskHeadingLevel.Provider>
      </div>
    </dialog>,
    document.body,
  )
}
