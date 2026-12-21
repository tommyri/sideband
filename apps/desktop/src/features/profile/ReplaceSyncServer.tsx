import { useState } from 'react'
import { ServerIdentity } from '../../components/ServerIdentity'
import type { ProfileSyncStatus } from '../../lib/generated/ProfileSyncStatus'
import type { SyncServer } from '../../lib/generated/SyncServer'
import { relayLabel } from './syncStatus'
import { replaceSyncServer } from './syncServersApi'
import { friendlyError } from '../onboarding/validation'

/**
 * Replace one sync server with another community that offers sync. The old
 * server is never contacted. The switch completes only after the new one
 * confirms a current encrypted copy; until then the old pair stays in use.
 */
export function ReplaceSyncServer({
  profileId,
  servers,
  available,
  progress,
  onCancel,
  onReload,
  onReplaced,
}: {
  profileId?: string
  servers: SyncServer[]
  available: SyncServer[]
  progress: ProfileSyncStatus | null
  onCancel: () => void
  onReload: () => void
  onReplaced: (server: SyncServer) => void
}) {
  const [selected, setOld] = useState<SyncServer | null>(null)
  const old = servers.find((server) => server.id === selected?.id)
  const [busy, setBusy] = useState<string | null>(null)
  const [error, setError] = useState('')
  const status = (id: string) => progress?.servers.find((s) => s.server.id === id)

  if (!old)
    return (
      <>
        <h3>Replace a sync server</h3>
        <p>Choose the server you want to replace.</p>
        <ul>
          {servers.map((server) => (
            <li key={server.id}>
              <ServerIdentity
                {...server}
                hasPublicIcon={!!available.find((s) => s.id === server.id)?.hasPublicIcon}
              />
              <span className="profile-sync-state">{relayLabel(status(server.id))}</span>
              <button
                className="button secondary"
                aria-label={`Choose ${server.name}`}
                onClick={() => setOld(server)}
              >
                Choose
              </button>
            </li>
          ))}
        </ul>
        <div className="profile-sync-actions">
          <button className="button secondary" onClick={onCancel}>
            Cancel
          </button>
        </div>
      </>
    )

  const candidates = available.filter((s) => !servers.some((chosen) => chosen.id === s.id))
  const [only] = candidates
  const other = servers.find((s) => s.id !== old.id)
  async function use(server: SyncServer) {
    if (!old) return
    setBusy(server.id)
    setError('')
    try {
      await replaceSyncServer(old.id, server.id, profileId)
      onReplaced(server)
    } catch (e) {
      setError(friendlyError(e))
    } finally {
      setBusy(null)
    }
  }
  return (
    <>
      <h3>Replace {old.name}?</h3>
      {candidates.length ? (
        <>
          <p>
            {candidates.length === 1 && only
              ? `${only.name} will receive a current encrypted copy before the switch completes.`
              : 'The server you choose will receive a current encrypted copy before the switch completes.'}
          </p>
          <ul>
            {candidates.map((server) => (
              <li key={server.id}>
                <ServerIdentity {...server} />
                <button
                  className="button primary"
                  disabled={!!busy}
                  onClick={() => void use(server)}
                >
                  {busy === server.id ? `Saving a copy to ${server.name}…` : `Use ${server.name}`}
                </button>
              </li>
            ))}
          </ul>
        </>
      ) : (
        <p>
          No other server you belong to offers sync right now. Reconnect to one, then check again.
        </p>
      )}
      {other && (
        <p>
          <strong>Your other sync server</strong>
          <br />
          {other.name} will continue to sync throughout the change.
        </p>
      )}
      {error && <p role="alert">{error}</p>}
      <div className="profile-sync-actions">
        {!candidates.length && (
          <button className="button primary" onClick={onReload}>
            Check again
          </button>
        )}
        <button className="button secondary" disabled={!!busy} onClick={onCancel}>
          Keep current servers
        </button>
      </div>
    </>
  )
}
