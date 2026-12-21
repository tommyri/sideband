import { useEffect, useRef, useState } from 'react'
import type { SyncOptions } from '../../lib/generated/SyncOptions'
import type { SyncServer } from '../../lib/generated/SyncServer'
import { friendlyError } from '../onboarding/validation'
import { listNames } from './deviceNames'
import { useTaskHeadings } from './headingLevel'
import { deleteSyncCopy, removeSyncServer, reviewSyncCopy } from './syncServersApi'

type Step = 'manage' | 'details' | 'unconfirmed' | { revision: string }

export function SyncDecision({
  server,
  options,
  onBackup,
  onBack,
  onDone,
}: {
  server: SyncServer
  options: SyncOptions
  onBackup?: () => void
  onBack: () => void
  onDone: (message: string) => void
}) {
  const { Title } = useTaskHeadings()
  const heading = useRef<HTMLHeadingElement>(null)
  const { profileId, profileName, servers, available } = options
  const peers = listNames(options.otherDevices) || 'Other computers'
  const [step, setStep] = useState<Step>(
    servers.some((s) => s.id === server.id) ? 'manage' : 'details',
  )
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const keep = servers.find((s) => s.id !== server.id)
  const offline = keep && !available.some((s) => s.id === keep.id)
  const deleting = typeof step === 'object'
  useEffect(() => heading.current?.focus(), [step])
  function cancel() {
    if (deleting) setStep('details')
    else onBack()
  }
  async function proceed() {
    setBusy(true)
    setError('')
    try {
      if (step === 'manage') {
        await removeSyncServer(profileId, server.id, keep?.id ?? null)
        onDone('')
      } else if (deleting) {
        await deleteSyncCopy(profileId, server.id, step.revision)
        onDone(server.name + ' confirmed deletion of its copy.')
      } else {
        const revision = await reviewSyncCopy(profileId, server.id)
        if (revision === null) onDone(server.name + ' confirmed it has no stored copy.')
        else setStep({ revision })
      }
    } catch (e) {
      if (step === 'manage') setError(friendlyError(e))
      else {
        setStep('unconfirmed')
        if (e && typeof e === 'object' && 'code' in e && e.code === 'copy_changed')
          setError(friendlyError(e))
      }
    } finally {
      setBusy(false)
    }
  }

  const title =
    step === 'manage'
      ? keep
        ? 'Remove ' + server.name + '?'
        : 'Turn off sync here?'
      : deleting
        ? 'Delete this stored copy?'
        : 'Stored copy'
  const action =
    step === 'manage'
      ? keep
        ? 'Remove server'
        : 'Turn off sync'
      : deleting
        ? 'Delete copy'
        : step === 'details'
          ? 'Delete stored copy…'
          : 'Try again'
  return (
    <section
      className="profile-sync sync-page"
      aria-label="Sync server"
      onKeyDown={(event) => {
        if (event.key !== 'Escape') return
        event.preventDefault()
        event.stopPropagation()
        if (!busy) cancel()
      }}
    >
      <Title className="settings-page-title" tabIndex={-1} ref={heading}>
        {title}
      </Title>
      <p>
        {profileName} · {server.name} · {server.target.host}
        {server.target.port === 443 ? '' : ':' + server.target.port}
      </p>
      {step === 'manage' &&
        (keep ? (
          <>
            {offline ? (
              <div className="sync-note warning">
                <strong>{keep.name} is offline</strong>
                We can’t check your remaining copy yet. Reconnect {keep.name} or replace it before
                removing {server.name}.
              </div>
            ) : (
              <div className="sync-note">
                <strong>{keep.name} stays connected</strong>
                We’ll check that {keep.name} has your latest changes. {peers} will learn about the
                removal through {keep.name}.
              </div>
            )}
            <p>
              You’ll stay a member of {server.name}. Its encrypted copy will remain until you delete
              it separately.
            </p>
          </>
        ) : (
          <>
            <div className="sync-note warning">
              <strong>This is your last sync server</strong>
              Sync stops here immediately. You’ll need a sync server to link another device. {
                peers
              }{' '}
              may keep syncing until you turn it off there.
            </div>
            <p>
              Your local profile, account and stored copy stay in place. You can delete that copy
              separately.
            </p>
            {onBackup && (
              <button className="button secondary" disabled={busy} onClick={onBackup}>
                Back up first
              </button>
            )}
          </>
        ))}
      {step === 'details' && (
        <>
          <div className="sync-note">
            <strong>Sync is off here</strong>
            This server may still have an encrypted copy of {profileName}. Deleting it won’t remove
            your local profile or leave the server.
          </div>
          <p>Check your other devices. A computer still syncing here could upload a new copy.</p>
        </>
      )}
      {deleting && (
        <>
          <div className="sync-note warning">
            <strong>This can’t be undone</strong>
            Delete {profileName}’s encrypted copy from {server.name} only. Other devices and backups
            are unchanged. Make sure you can recover your profile.
          </div>
          <p>Other computers still using this server may upload a new copy.</p>
        </>
      )}
      {step === 'unconfirmed' && (
        <div className="sync-note warning" role="alert">
          <strong>Deletion not confirmed</strong>
          {error ||
            'We couldn’t confirm deletion with ' +
              server.name +
              '. Its copy may still exist. Sync stays off here. Reconnect with this profile and try again.'}
        </div>
      )}
      {step === 'manage' && error && <p role="alert">{error}</p>}
      <div className="sync-footer">
        {step === 'manage' && offline ? (
          <button className="button primary" onClick={onBack}>
            Back to servers
          </button>
        ) : (
          <>
            <button className="button secondary" disabled={busy} onClick={cancel}>
              {step === 'details' ? 'Back' : step === 'unconfirmed' ? 'Done' : 'Cancel'}
            </button>
            <button
              className={
                deleting || step === 'details' ? 'button primary sync-delete' : 'button primary'
              }
              disabled={busy}
              onClick={() => void proceed()}
            >
              {busy ? 'Checking…' : action}
            </button>
          </>
        )}
      </div>
    </section>
  )
}
