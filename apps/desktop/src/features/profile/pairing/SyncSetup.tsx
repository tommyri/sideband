import { useEffect, useEffectEvent, useRef, useState } from 'react'
import { serverSettings, saveServerSettings } from '../../admin/serverSettingsApi'
import { friendlyError } from '../../onboarding/validation'
import { useAppStore } from '../../../store/app-store'
import { useVoiceStore } from '../../voice/store'
import type { SyncOptions } from '../../../lib/generated/SyncOptions'
import type { SyncServer } from '../../../lib/generated/SyncServer'
import { chooseSyncServer, listSyncServers } from '../syncServersApi'
import { relayAddress } from './api'

type Props = {
  profileId: string
  start: () => Promise<void>
  backup: () => void
  cancel: () => void
  pending: boolean
  failed: boolean
  clearError: () => void
}

export function SyncSetup({
  profileId,
  start,
  backup,
  cancel,
  pending,
  failed,
  clearError,
}: Props) {
  const [options, setOptions] = useState<SyncOptions>()
  const [selection, setSelection] = useState<SyncServer>()
  const [admin, setAdmin] = useState<string>()
  const [checking, setChecking] = useState(0)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const servers = useAppStore((s) => s.servers)
  const views = useVoiceStore((s) => s.views)
  const managed = servers.filter(
    (s) =>
      s.status.kind === 'connected' &&
      s.connectedProfileId === profileId &&
      views[s.id]?.canManageServer,
  )
  const host = managed.find((s) => s.id === admin)
  const active = useRef(false)
  const ready = useEffectEvent(start)
  useEffect(() => {
    let live = true
    active.current = true
    void listSyncServers(profileId).then(
      (result) => {
        if (!live) return
        setOptions(result)
        if (result.chosen) void ready()
      },
      (e: unknown) => {
        if (live) setError(friendlyError(e))
      },
    )
    return () => {
      live = false
      active.current = false
    }
  }, [profileId, checking])
  function refresh() {
    clearError()
    setSelection(undefined)
    setOptions(undefined)
    setError('')
    setAdmin(undefined)
    setChecking((i) => i + 1)
  }
  const available = options?.available ?? []
  const selected = selection ?? (available.length === 1 ? available[0] : undefined)
  async function confirm() {
    if (busy || pending) return
    setBusy(true)
    setError('')
    try {
      if (host) {
        // Only change hosting. The server checks permission and the settings revision.
        const { fields } = await serverSettings(host.id)
        if (!active.current) return
        if (!fields.profileSync) await saveServerSettings(host.id, { ...fields, profileSync: true })
        if (active.current) refresh()
      } else if (selected) {
        await chooseSyncServer(selected.id, profileId)
        if (active.current) await start()
      }
    } catch (e) {
      if (active.current) setError(friendlyError(e))
    } finally {
      if (active.current) setBusy(false)
    }
  }
  function row(server: SyncServer, choose = false) {
    return (
      <div className="pair-row" key={server.id}>
        <span className="pair-mark" aria-hidden="true">
          {Array.from(server.name)[0]}
        </span>
        <div>
          <strong>{server.name}</strong>
          <small>{relayAddress(server.target)}</small>
        </div>
        {choose ? (
          <button className="button secondary" onClick={() => setSelection(server)}>
            Choose
          </button>
        ) : (
          available.length === 1 && <small>Only server offering sync</small>
        )}
      </div>
    )
  }
  const errorLabel = error && <p role="alert">{error}</p>
  const backupLink = (
    <button className="pair-link" onClick={backup} disabled={busy}>
      Use a backup instead
    </button>
  )
  if (failed || pending || options?.chosen || !options)
    return (
      <>
        <h2>{failed || error ? 'Couldn’t create a private link' : 'Add another computer'}</h2>
        {errorLabel}
        {failed || error ? (
          <>
            <div className="pair-actions">
              <button className="button primary" onClick={refresh}>
                Try again
              </button>
              <button className="button secondary" onClick={cancel}>
                Cancel
              </button>
            </div>
            {backupLink}
          </>
        ) : (
          <>
            <p role="status">
              {pending || options?.chosen
                ? 'Creating your private link…'
                : 'Checking your servers…'}
            </p>
            <button className="button secondary" onClick={cancel}>
              Cancel
            </button>
          </>
        )}
      </>
    )
  if (!available.length && !host)
    return (
      <>
        <h2>
          {checking && !managed.length
            ? 'Still no server available'
            : 'No server offers profile sync'}
        </h2>
        <p>
          You can still bring your profile over with a backup file and its 12 recovery words. Future
          changes won’t sync automatically.
        </p>
        {managed.map((s) => (
          <div className="pair-row" key={s.id}>
            <span className="pair-mark" aria-hidden="true">
              {Array.from(s.label)[0]}
            </span>
            <div>
              <strong>{s.label}</strong>
              <small>You manage this server.</small>
            </div>
            <button className="button secondary" onClick={() => setAdmin(s.id)}>
              Review settings
            </button>
          </div>
        ))}
        <p>
          {managed.length
            ? 'You can allow all members to store encrypted profiles on a server you manage.'
            : 'If a server is offline, reconnect and check again. You can also ask a server owner to turn on profile sync.'}
        </p>
        <div className="pair-actions">
          <button className="button primary" onClick={backup}>
            Use a backup file
          </button>
          <button className="button secondary" onClick={refresh}>
            Check again
          </button>
          <button onClick={cancel}>Cancel</button>
        </div>
      </>
    )
  if (host)
    return (
      <>
        <h2>Offer profile sync on {host.label}?</h2>
        <p>
          This changes the server for everyone. Members will be able to store an encrypted copy of
          their profile on {host.label}.
        </p>
        {row({ id: host.id, name: host.label, target: host, hasPublicIcon: false })}
        <p>You’ll choose separately whether to save {options.profileName}’s profile here.</p>
        {errorLabel}
        <div className="pair-actions">
          <button className="button primary" disabled={busy} onClick={() => void confirm()}>
            {busy ? 'Enabling…' : 'Enable for all members'}
          </button>
          <button
            className="button secondary"
            disabled={busy}
            onClick={() => {
              setError('')
              setAdmin(undefined)
            }}
          >
            Cancel
          </button>
        </div>
      </>
    )
  return (
    <>
      <h2>
        {error && selected
          ? selected.name + ' didn’t confirm the copy'
          : selected
            ? 'Use ' + selected.name + ' for profile sync?'
            : 'Choose where to sync'}
      </h2>
      <p>
        To link your computers, Sideband stores an encrypted copy of {options.profileName}’s profile
        on a server you use. Only your profile can open the copy.
      </p>
      {selected ? (
        <>
          {row(selected)}
          <p className="pair-note">You can change this later in Settings → Profile sync.</p>
        </>
      ) : (
        available.map((s) => row(s, true))
      )}
      {errorLabel}
      <div className="pair-actions">
        {selected && (
          <button className="button primary" disabled={busy} onClick={() => void confirm()}>
            {busy ? 'Saving a copy…' : error ? 'Try again' : 'Use this server'}
          </button>
        )}
        <button
          className="button secondary"
          disabled={busy}
          onClick={() => {
            if (selection) {
              setSelection(undefined)
              setError('')
            } else cancel()
          }}
        >
          {selection ? 'Back' : 'Cancel'}
        </button>
      </div>
      {backupLink}
    </>
  )
}
