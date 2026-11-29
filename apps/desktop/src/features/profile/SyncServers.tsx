import { useEffect, useState } from 'react'
import { ServerIdentity } from '../../components/ServerIdentity'
import type { SyncServer } from '../../lib/generated/SyncServer'
import type { SyncOptions } from '../../lib/generated/SyncOptions'
import type { ProfileSyncStatus } from '../../lib/generated/ProfileSyncStatus'
import {
  listSyncServers,
  chooseSyncServer,
  verifySyncCopy,
  profileSyncStatus,
  onProfileSync,
} from './syncServersApi'
import { friendlyError } from '../onboarding/validation'
import './sync-servers.css'

export function SyncServers({ onManageBackup }: { onManageBackup?: () => void }) {
  const [options, setOptions] = useState<SyncOptions | null>(null)
  const [confirm, setConfirm] = useState<SyncServer | null>(null)
  const [refresh, setRefresh] = useState(0)
  const [busy, setBusy] = useState<'save' | 'verify' | null>(null)
  const [notice, setNotice] = useState('')
  const [error, setError] = useState('')
  const [missing, setMissing] = useState(false)
  const [progress, setProgress] = useState<ProfileSyncStatus | null>(null)
  // Sync progress is separate from whether the sync server is reachable now.
  useEffect(() => {
    let current = true
    const update = () =>
      void profileSyncStatus()
        .then((status) => {
          if (current) setProgress(status)
        })
        .catch(() => {})
    update()
    const stop = onProfileSync(update).catch(() => () => {})
    return () => {
      current = false
      void stop.then((unlisten) => unlisten())
    }
  }, [refresh])
  useEffect(() => {
    let current = true
    void listSyncServers()
      .then((result) => {
        if (current) setOptions(result)
      })
      .catch((e) => {
        if (current) setError(friendlyError(e))
      })
    return () => {
      current = false
    }
  }, [refresh])

  function reload() {
    setOptions(null)
    setConfirm(null)
    setNotice('')
    setError('')
    setMissing(false)
    setRefresh((n) => n + 1)
  }
  async function choose(server: SyncServer) {
    setBusy('save')
    setError('')
    setNotice('')
    try {
      await chooseSyncServer(server.id)
      setConfirm(null)
      setOptions((current) => current && { ...current, chosen: server })
      void profileSyncStatus()
        .then(setProgress)
        .catch(() => {})
      setMissing(false)
      setNotice('Encrypted profile copy saved.')
    } catch (e) {
      setError(friendlyError(e))
    } finally {
      setBusy(null)
    }
  }
  async function checkCopy() {
    setBusy('verify')
    setNotice('')
    setError('')
    try {
      await verifySyncCopy()
      setMissing(false)
      setNotice('Sideband opened and verified your encrypted copy.')
    } catch (e) {
      setMissing(!!e && typeof e === 'object' && 'code' in e && e.code === 'copy_missing')
      setError(friendlyError(e))
    } finally {
      setBusy(null)
    }
  }

  const chosen = options?.chosen
  const available = options?.available ?? []
  const online = chosen && available.find((server) => server.id === chosen.id)
  const backupAction = onManageBackup && (
    <button className="button secondary" onClick={onManageBackup}>
      Manage recovery backup
    </button>
  )
  return (
    <section className="profile-sync" aria-label="Sync server">
      {confirm ? (
        <>
          <h3>Use {confirm.name} for sync?</h3>
          <ServerIdentity {...confirm} />
          <p>
            Sideband will save an encrypted copy of your profile here. Only your profile can open
            it. Your computer may ask to unlock your profile key when you save the copy.
          </p>
          <div className="profile-confirm-actions">
            <button
              className="button primary"
              disabled={!!busy}
              onClick={() => void choose(confirm)}
            >
              {busy === 'save' ? 'Saving…' : 'Use this server'}
            </button>
            <button
              className="button secondary"
              disabled={!!busy}
              onClick={() => {
                setConfirm(null)
                setError('')
              }}
            >
              Cancel
            </button>
          </div>
        </>
      ) : chosen ? (
        <>
          <h3>Your sync server</h3>
          <ServerIdentity {...(online || chosen)} hasPublicIcon={online?.hasPublicIcon ?? false} />
          {online ? (
            <p>Your encrypted profile copy is stored here.</p>
          ) : (
            <p>This server is unavailable. Your profile is still on this device.</p>
          )}
          {progress && (
            <p role="status">
              {progress.pending
                ? 'Waiting to sync. Keep this device available until a sync server reconnects.'
                : 'Your sync server has the latest profile update.'}
            </p>
          )}
          <div className="profile-sync-actions">
            {!online && backupAction}
            {online && (
              <button
                className="button primary"
                disabled={!!busy}
                onClick={() => void choose(chosen)}
              >
                {busy === 'save' ? 'Saving…' : missing ? 'Save a new copy' : 'Save current profile'}
              </button>
            )}
            <button
              className="button secondary"
              disabled={!!busy}
              onClick={() => (online ? void checkCopy() : reload())}
            >
              {busy === 'verify' ? 'Checking…' : online ? 'Verify saved copy' : 'Check again'}
            </button>
          </div>
        </>
      ) : (
        <>
          <h3>
            {options && !available.length ? 'No sync servers available' : 'Choose a sync server'}
          </h3>
          {!options && !error && <p role="status">Checking your servers…</p>}
          {!!available.length && (
            <>
              <p>Choose a community you belong to for your encrypted profile copy.</p>
              <ul>
                {available.map((server) => (
                  <li key={server.id}>
                    <ServerIdentity {...server} />
                    <button
                      className="button secondary"
                      aria-label={`Choose ${server.name}`}
                      onClick={() => {
                        setConfirm(server)
                        setError('')
                      }}
                    >
                      Choose
                    </button>
                  </li>
                ))}
              </ul>
            </>
          )}
          {options && !available.length && (
            <p>
              Keep using your profile on this device. Ask a community owner to enable profile sync
              or join a server that offers it.
            </p>
          )}
          {!!options?.unchecked && (
            <p>
              Reconnect to your joined servers with your profile to check whether they offer sync.
            </p>
          )}
          {(options || error) && (
            <div className="profile-sync-actions">
              {options && !available.length && backupAction}
              <button className="button secondary" onClick={reload}>
                Check again
              </button>
            </div>
          )}
        </>
      )}
      {notice && <p role="status">{notice}</p>}
      {error && <p role="alert">{error}</p>}
    </section>
  )
}
