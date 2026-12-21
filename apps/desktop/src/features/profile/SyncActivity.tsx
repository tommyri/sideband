import { useEffect, useRef, useState } from 'react'
import { ArrowLeft } from 'lucide-react'
import { ServerIdentity } from '../../components/ServerIdentity'
import type { ProfileSyncStatus } from '../../lib/generated/ProfileSyncStatus'
import type { SyncServer } from '../../lib/generated/SyncServer'
import { useTaskHeadings } from './headingLevel'
import { relayLabel, syncSummary } from './syncStatus'
import { syncProfileNow } from './syncServersApi'
import { friendlyError } from '../onboarding/validation'

/** Nested page under Profile sync: how far the latest change has traveled. */
export function SyncActivity({
  progress,
  servers,
  onBack,
}: {
  progress: ProfileSyncStatus
  /** Reachable servers, for their public logos. */
  servers: SyncServer[]
  onBack: () => void
}) {
  const { Title } = useTaskHeadings()
  const heading = useRef<HTMLHeadingElement>(null)
  // Checking lasts until the next progress update arrives.
  const [checkedAt, setCheckedAt] = useState<ProfileSyncStatus | null>(null)
  const checking = checkedAt === progress
  const [error, setError] = useState('')
  useEffect(() => heading.current?.focus(), [])
  const summary = progress.servers.length
    ? syncSummary(progress, servers)
    : {
        heading: progress.server ? 'Saved on this device' : 'Sync is off on this computer',
        detail: progress.server
          ? 'Your sync server is unavailable.'
          : 'Your local profile and memberships are still here.',
      }
  const settled = progress.servers.every((s) => s.current)
  async function check() {
    setCheckedAt(progress)
    setError('')
    try {
      await syncProfileNow()
    } catch (e) {
      setCheckedAt(null)
      setError(friendlyError(e))
    }
  }
  return (
    <div className="profile-sync-activity">
      <button
        type="button"
        className="profile-back"
        aria-label="Back to profile sync"
        onClick={onBack}
      >
        <ArrowLeft size={18} />
        Profile sync
      </button>
      <Title tabIndex={-1} ref={heading} className="profile-task-title">
        {summary.heading}
      </Title>
      <p role="status">{summary.detail}</p>
      <ul>
        {progress.servers.map((status) => {
          const online = servers.find((s) => s.id === status.server.id)
          return (
            <li key={status.server.id}>
              <ServerIdentity
                {...(online ?? status.server)}
                hasPublicIcon={!!online?.hasPublicIcon}
              />
              <span className="profile-sync-state">{relayLabel(status)}</span>
            </li>
          )
        })}
      </ul>
      <div className="profile-sync-actions">
        {settled ? (
          <button className="button primary" onClick={onBack}>
            Open sync settings
          </button>
        ) : (
          <button className="button primary" disabled={checking} onClick={() => void check()}>
            {checking ? 'Checking…' : 'Check again'}
          </button>
        )}
      </div>
      {error && <p role="alert">{error}</p>}
    </div>
  )
}
