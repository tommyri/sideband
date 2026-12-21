import { useEffect, useRef, useState } from 'react'
import { ServerIdentity } from '../../components/ServerIdentity'
import { liveIdentity } from '../../lib/serverName'
import { useAppStore } from '../../store/app-store'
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
import { SyncDecision } from './SyncDecision'
import { listNames } from './deviceNames'
import { useTaskHeadings } from './headingLevel'
import { ReplaceSyncServer } from './ReplaceSyncServer'
import { SyncActivity } from './SyncActivity'
import { relayLabel, syncSummary } from './syncStatus'
import './sync-servers.css'

export function SyncServers({
  profileId,
  onManageBackup,
  activity,
  onActivity,
}: {
  profileId?: string
  onManageBackup?: () => void
  /** Whether the nested Sync activity page is open, when the host draws the page title. */
  activity?: boolean
  onActivity?: (open: boolean) => void
}) {
  const { Title, Subtitle } = useTaskHeadings()
  const [decision, setDecision] = useState<SyncServer | null>(null)
  const decisionButton = useRef<string | null>(null)
  const [ownActivity, setOwnActivity] = useState(false)
  const activityOpen = activity ?? ownActivity
  const setActivity = onActivity ?? setOwnActivity
  const [view, setView] = useState<'main' | 'add' | 'replace' | 'choose'>('main')
  const activityButton = useRef<HTMLButtonElement>(null)
  const wasOpen = useRef(activityOpen)
  useEffect(() => {
    // Back from Sync activity returns to the control that opened it.
    if (wasOpen.current && !activityOpen) activityButton.current?.focus()
    wasOpen.current = activityOpen
  }, [activityOpen])
  const [options, setOptions] = useState<SyncOptions | null>(null)
  const displayed = useRef<SyncOptions | null>(null)
  useEffect(() => {
    displayed.current = options
  }, [options])
  const [candidate, setConfirm] = useState<SyncServer | null>(null)
  const [refresh, setRefresh] = useState(0)
  const [busy, setBusy] = useState<'save' | 'verify' | null>(null)
  const [notice, setNotice] = useState('')
  const [error, setError] = useState('')
  const [missing, setMissing] = useState(false)
  const [progress, setProgress] = useState<ProfileSyncStatus | null>(null)
  // Sync progress is separate from whether the sync server is reachable now.
  useEffect(() => {
    let current = true
    const update = (background = false) =>
      void profileSyncStatus(profileId)
        .then((status) => {
          if (!current) return
          setProgress(status)
          const visible = displayed.current
          // Linked devices can replace the list during an open session.
          if (
            background &&
            visible &&
            (status.servers.length !== visible.servers.length ||
              status.servers.some(({ server }, i) => server.id !== visible.servers[i]?.id))
          ) {
            setDecision(null)
            setConfirm(null)
            setView('main')
            setRefresh((n) => n + 1)
          }
        })
        .catch(() => {})
    update()
    const stop = onProfileSync(() => update(true)).catch(() => () => {})
    return () => {
      current = false
      void stop.then((unlisten) => unlisten())
    }
  }, [refresh, profileId])
  useEffect(() => {
    let current = true
    void listSyncServers(profileId)
      .then((result) => {
        if (current) setOptions(result)
      })
      .catch((e) => {
        if (current) setError(friendlyError(e))
      })
    return () => {
      current = false
    }
  }, [refresh, profileId])

  function reload() {
    setOptions(null)
    setConfirm(null)
    setView('main')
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
      await chooseSyncServer(server.id, profileId)
      setConfirm(null)
      setView('main')
      setOptions(
        (current) =>
          current && {
            ...current,
            chosen: current.chosen ?? server,
            stored: current.stored.filter((s) => s.id !== server.id),
            servers: current.servers.some((s) => s.id === server.id)
              ? current.servers
              : [...current.servers, server],
          },
      )
      void profileSyncStatus(profileId)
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
  /** Refresh the lists after a server was added or replaced. */
  async function refreshed(notice: (status: ProfileSyncStatus | null) => string) {
    const [list, status] = await Promise.all([
      listSyncServers(profileId).catch(() => null),
      profileSyncStatus(profileId).catch(() => null),
    ])
    if (list) setOptions(list)
    if (status) setProgress(status)
    setView('main')
    setNotice(notice(status))
  }
  async function add(server: SyncServer) {
    setBusy('save')
    setError('')
    setNotice('')
    try {
      await chooseSyncServer(server.id, profileId)
      await refreshed(() => 'Encrypted profile copy saved.')
    } catch (e) {
      setError(friendlyError(e))
    } finally {
      setBusy(null)
    }
  }
  /** Save the current profile to every sync server that is reachable now. */
  async function saveAll(online: SyncServer[], offline: SyncServer[]) {
    setBusy('save')
    setError('')
    setNotice('')
    try {
      for (const server of online) await chooseSyncServer(server.id, profileId, true)
      void profileSyncStatus(profileId)
        .then(setProgress)
        .catch(() => {})
      setMissing(false)
      setNotice(
        offline.length
          ? `Saved to ${online.map((s) => s.name).join(' and ')}. Save again when ${offline.map((s) => s.name).join(' and ')} is back.`
          : 'Encrypted profile copy saved.',
      )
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
      await verifySyncCopy(profileId)
      setMissing(false)
      setNotice('Sideband opened and verified your encrypted copy.')
    } catch (e) {
      setMissing(!!e && typeof e === 'object' && 'code' in e && e.code === 'copy_missing')
      setError(friendlyError(e))
    } finally {
      setBusy(null)
    }
  }

  const connected = useAppStore((state) => state.servers)
  const current = (server: SyncServer) => liveIdentity(connected, server.target, server)
  const confirm = candidate && current(candidate)
  const chosen = options?.chosen && current(options.chosen)
  const chosenAll = options?.servers.map(current) ?? []
  const available = options?.available.map(current) ?? []
  const reachable = chosenAll.filter((s) => available.some((a) => a.id === s.id))
  const unreachable = chosenAll.filter((s) => !available.some((a) => a.id === s.id))
  const status = (id: string) => progress?.servers.find((s) => s.server.id === id)
  const backupAction = onManageBackup && (
    <button className="button secondary" onClick={onManageBackup}>
      Manage recovery backup
    </button>
  )
  const others = available.filter((s) => !chosenAll.some((c) => c.id === s.id))
  if (decision && options)
    return (
      <SyncDecision
        server={decision}
        options={options}
        onBackup={onManageBackup}
        onBack={() => {
          setDecision(null)
          requestAnimationFrame(() => {
            const button = Array.from(
              document.querySelectorAll<HTMLButtonElement>('.sync-page li button'),
            ).find((b) => b.getAttribute('aria-label') === decisionButton.current)
            button?.focus()
          })
        }}
        onDone={(message) => {
          setDecision(null)
          reload()
          setNotice(message)
        }}
      />
    )
  if (activityOpen && progress)
    return (
      <section className="profile-sync" aria-label="Sync activity">
        <SyncActivity progress={progress} servers={available} onBack={() => setActivity(false)} />
        <div className="profile-sync-actions">
          {reachable.length > 0 && (
            <button
              className="button primary"
              disabled={!!busy}
              onClick={() => void saveAll(reachable, unreachable)}
            >
              {busy === 'save' ? 'Saving…' : missing ? 'Save a new copy' : 'Save current profile'}
            </button>
          )}
          {chosen && (reachable.length > 0 || progress.servers.every((s) => s.current)) && (
            <button
              className="button secondary"
              disabled={!!busy}
              onClick={() => {
                if (reachable.length) void checkCopy()
                else {
                  setActivity(false)
                  reload()
                }
              }}
            >
              {busy === 'verify'
                ? 'Checking…'
                : reachable.length
                  ? 'Verify saved copy'
                  : 'Check again'}
            </button>
          )}
          {backupAction}
        </div>
        {options && notice && <p role="status">{notice}</p>}
        {error && <p role="alert">{error}</p>}
      </section>
    )
  const stored = options?.stored ?? []
  if (
    options &&
    view === 'main' &&
    !confirm &&
    (chosen || options.stopped || stored.length || notice)
  ) {
    const devices = options.thisDevice
      ? [options.thisDevice, ...options.otherDevices]
      : options.otherDevices
    function row(server: SyncServer, active: boolean, compact = false) {
      const action = active ? 'Manage' : 'Details'
      const detail = active
        ? relayLabel(status(server.id))
        : chosen
          ? 'No longer syncing'
          : 'Copy retained'
      const open = () => {
        decisionButton.current = action + ' ' + server.name
        setDecision(server)
      }
      if (compact)
        return (
          <li key={server.id} className="sync-extra">
            <button type="button" aria-label={action + ' ' + server.name} onClick={open}>
              {server.name} · Check stored copy
            </button>
          </li>
        )
      return (
        <li className="sync-row" key={server.id}>
          <div>
            <strong>{server.name}</strong>
            <div>
              {server.target.host}
              {server.target.port === 443 ? '' : ':' + server.target.port} · <span>{detail}</span>
            </div>
          </div>
          <button
            className="button secondary"
            aria-label={action + ' ' + server.name}
            onClick={open}
          >
            {action}
          </button>
        </li>
      )
    }
    return (
      <section className="profile-sync sync-page" aria-label="Sync server">
        <Title className="settings-page-title" tabIndex={-1}>
          Sync servers
        </Title>
        <p>
          {options.profileName}
          {devices.length ? ' · ' + listNames(devices) : ''}
        </p>
        {chosen ? (
          <>
            <ul>{chosenAll.map((s) => row(s, true))}</ul>
            {progress && (
              <p role="status">
                {chosenAll.length === 1 && !reachable.length && 'This server is unavailable. '}
                {chosenAll.length === 1 && !progress.pending
                  ? 'Syncing through ' + chosen.name + ' only.'
                  : syncSummary(progress, chosenAll).detail}
              </p>
            )}
          </>
        ) : (
          <div className="sync-note">
            <strong>Sync is off on this computer</strong>
            Your local profile and memberships are still here. Check{' '}
            {listNames(options.otherDevices) || 'your other computers'} separately before relying on
            this change.
          </div>
        )}
        {(stored.length > 0 || (!chosen && notice)) && (
          <>
            <Subtitle>Stored copies</Subtitle>
            <ul>{stored.map((server, index) => row(server, false, index > 0))}</ul>
          </>
        )}
        {options && notice && <p role="status">{notice}</p>}
        {error && <p role="alert">{error}</p>}
        <div className="sync-footer peers">
          <button
            ref={activityButton}
            className="button secondary"
            disabled={!progress}
            onClick={() => setActivity(true)}
          >
            View sync activity
          </button>
          <button
            className="button secondary"
            onClick={() => {
              setView(!chosen ? 'choose' : chosenAll.length > 1 ? 'replace' : 'add')
              setNotice('')
              setError('')
            }}
          >
            {!chosen
              ? 'Choose server'
              : chosenAll.length > 1
                ? 'Replace a sync server'
                : 'Add a second server'}
          </button>
        </div>
      </section>
    )
  }
  return (
    <section className="profile-sync" aria-label="Sync server">
      <Title className="settings-page-title" tabIndex={-1}>
        Sync servers
      </Title>
      {options?.profileName && <p>{options.profileName}</p>}
      {view === 'replace' && chosenAll.length > 1 ? (
        <ReplaceSyncServer
          profileId={profileId}
          servers={chosenAll}
          available={available}
          progress={progress}
          onCancel={() => setView('main')}
          onReload={() => {
            setOptions(null)
            setRefresh((n) => n + 1)
          }}
          onReplaced={(server) =>
            void refreshed((current) =>
              current?.servers.every((s) => s.current)
                ? 'Replacement complete. Both servers have your latest encrypted update.'
                : `Replacement complete. ${server.name} has your latest encrypted update.`,
            )
          }
        />
      ) : view === 'add' && chosenAll.length === 1 ? (
        <>
          <h3>Add a second sync server</h3>
          <p>Choose another host so a single outage won’t interrupt sync.</p>
          {!options && <p role="status">Checking your servers…</p>}
          {!!available.length && (
            <ul>
              {available.map((server) => (
                <li key={server.id}>
                  <ServerIdentity {...server} />
                  {chosenAll.some((c) => c.id === server.id) ? (
                    <span className="profile-sync-state">Already in use</span>
                  ) : (
                    <button
                      className="button primary"
                      disabled={!!busy}
                      aria-label={`Use ${server.name} for sync`}
                      onClick={() => void add(server)}
                    >
                      {busy === 'save' ? 'Saving…' : 'Use for sync'}
                    </button>
                  )}
                </li>
              ))}
            </ul>
          )}
          {options && !others.length && (
            <p>
              No other server you belong to offers sync right now. Reconnect to one, then check
              again.
            </p>
          )}
          <div className="profile-sync-actions">
            {options && !others.length && (
              <button
                className="button primary"
                onClick={() => {
                  setOptions(null)
                  setRefresh((n) => n + 1)
                }}
              >
                Check again
              </button>
            )}
            <button className="button secondary" disabled={!!busy} onClick={() => setView('main')}>
              Cancel
            </button>
          </div>
        </>
      ) : confirm ? (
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
              {view === 'choose' && (
                <button className="button secondary" onClick={() => setView('main')}>
                  Back to servers
                </button>
              )}
              {options && !available.length && backupAction}
              <button className="button secondary" onClick={reload}>
                Check again
              </button>
            </div>
          )}
        </>
      )}
      {options && notice && <p role="status">{notice}</p>}
      {error && <p role="alert">{error}</p>}
    </section>
  )
}
