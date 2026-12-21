import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { ArrowLeft, ChevronRight } from 'lucide-react'
import type { LocalProfile } from '../../lib/generated/LocalProfile'
import type { LocalProfiles } from '../../lib/generated/LocalProfiles'
import { localProfiles, removeLocalProfile } from './managementApi'
import { refreshServers, useAppStore } from '../../store/app-store'
import { createLocalProfile } from '../onboarding/localProfile'
import { setServerDefault } from '../onboarding/server-profile-api'
import { friendlyError } from '../onboarding/validation'
import { openSettings, requestSettingsLeave } from '../settings/navigation'
import { useStartupPreference } from '../startup/preference'
import { useVoiceStore } from '../voice/store'
import { refreshProfileDetails } from './details'
import { DeviceList } from './DeviceList'
import { DevicePairing } from './pairing/DevicePairing'
import { clearBackupReminder } from './backup/reminder'
import { ProfileBackup } from './ProfileBackup'
import { ProfileEditor } from './ProfileEditor'
import { ProfileImage } from './ProfileImage'
import { TaskHeadingLevel } from './headingLevel'
import type { ProfileEdits } from './useProfileEdits'
import './profile-manager.css'

const tasks = {
  edit: 'Edit profile',
  pair: 'Link a device',
  devices: 'Devices',
  backup: 'Manage backup',
} as const
type Page =
  | keyof typeof tasks
  | 'home'
  | 'manage'
  | 'join'
  | 'restore'
  | 'remove'
  | 'create'
  | 'choose'
  | 'backupFirst'
type Props = {
  initial?: Page
  profileId?: string
  onSelect: (id?: string) => void
  edits: ProfileEdits
  focusName?: boolean
  onInstalling: (busy: boolean) => void
}

function accounts(profiles: LocalProfile[], serverId: string) {
  return profiles.flatMap((profile) =>
    profile.memberships
      .filter((m) => m.serverId === serverId)
      .map((m) => ({ profile, username: m.username })),
  )
}

function summary(profile: LocalProfile) {
  const [member] = profile.memberships
  if (!member) return profile.devices.join(' · ') || 'No servers yet'
  if (profile.memberships.length === 1) return member.name + '  ·  @' + member.username
  return profile.memberships.map((m) => m.name + ' · @' + m.username).join(', ')
}

function ProfileRow({
  profile,
  detail,
  action,
  selected,
  onClick,
  current,
  distinguish,
}: {
  profile: LocalProfile
  detail: string
  action: string
  selected?: boolean
  onClick: () => void
  current?: boolean
  distinguish: boolean
}) {
  return (
    <div className="local-row" data-selected={selected}>
      <ProfileImage {...profile} />
      <div>
        <strong>
          {profile.name}
          {current && '  ·  Current'}
        </strong>
        <p>{detail}</p>
      </div>
      <button
        type="button"
        className="button secondary"
        aria-label={action + ' ' + profile.name + (distinguish ? ', ' + detail : '')}
        aria-pressed={selected}
        onClick={onClick}
      >
        {action}
      </button>
    </div>
  )
}

export function ProfileManager({
  initial = 'home',
  profileId,
  onSelect,
  edits,
  focusName,
  onInstalling,
}: Props) {
  const [requestedPage, setPage] = useState<Page>(initial)
  const [data, setData] = useState<LocalProfiles>()
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [typed, setTyped] = useState('')
  const [choice, setChoice] = useState<{ id: string; name: string; revision: string }>()
  const [picked, setPicked] = useState<LocalProfile>()
  const [refresh, setRefresh] = useState(0)
  const servers = useAppStore((s) => s.servers)
  const active = useAppStore(
    (s) => s.servers.find((v) => v.id === s.selectedServerId)?.connectedProfileId,
  )
  const container = useRef<HTMLDivElement>(null)
  const profiles = data?.profiles ?? []
  const current =
    profiles.find((p) => p.id === active)?.id ??
    profiles.find((p) => p.connected.length)?.id ??
    profiles[0]?.id
  const profile = profiles.find((p) => p.id === (profileId ?? current))
  const needsProfile =
    requestedPage in tasks || ['manage', 'remove', 'backupFirst'].includes(requestedPage)
  const page = data && !profile && needsProfile ? 'home' : requestedPage
  const duplicateName = (p: LocalProfile) =>
    profiles.some((other) => other.id !== p.id && other.name === p.name)
  const members = useVoiceStore((s) => choice && s.views[choice.id]?.members)
  function accountDetail(id: string, username: string) {
    const selection = servers.find((s) => s.id === choice?.id)?.profileSelection
    const userId = selection?.memberships.find((m) => m.profileId === id)?.userId
    const role = members?.find((m) => m.id === userId && !m.deleted)?.roleName
    return '@' + username + (role ? ' · ' + role : '')
  }
  const multi = servers.filter((s) => s.profileSelection && accounts(profiles, s.id).length > 1)
  const reload = () => setRefresh((v) => v + 1)
  useEffect(() => {
    let live = true
    void localProfiles().then(
      (result) => {
        if (live) setData(result)
      },
      (e: unknown) => {
        if (live) setError(friendlyError(e))
      },
    )
    return () => {
      live = false
    }
  }, [refresh])
  const previous = useRef<Page>(page)
  const loaded = !!data
  useLayoutEffect(() => {
    if (!loaded) return
    const el = container.current
    el?.closest('.settings-content')?.scrollTo?.(0, 0)
    const restored =
      page === 'manage'
        ? el?.querySelector<HTMLElement>('[data-task="' + previous.current + '"]')
        : undefined
    const input = page === 'remove' ? el?.querySelector<HTMLElement>('input') : undefined
    const heading = el?.querySelector<HTMLElement>('h2')
    if (page !== 'edit') (restored ?? input ?? heading)?.focus()
    previous.current = page
  }, [page, loaded])
  function go(next: Page) {
    setError('')
    setTyped('')
    setPicked(undefined)
    setPage(next)
  }
  function changed() {
    void refreshProfileDetails().catch(() => {})
    void refreshServers().catch(() => {})
    reload()
  }
  function back() {
    if (page === 'backupFirst') {
      setData(undefined)
      reload()
      go('remove')
    } else go(profile && (page in tasks || page === 'remove') ? 'manage' : 'home')
  }
  async function run(action: () => Promise<void>) {
    if (busy) return
    setBusy(true)
    onInstalling(true)
    setError('')
    try {
      await action()
    } catch (e) {
      const code = (e as { code?: string }).code
      if (
        code === 'profile_changed' ||
        code === 'profile_connected' ||
        code === 'profile_choice_changed' ||
        code === 'profile_cleanup'
      ) {
        go('home')
        setData(undefined)
        changed()
      }
      setError(friendlyError(e))
    } finally {
      setBusy(false)
      onInstalling(false)
    }
  }
  function installed() {
    onSelect(undefined)
    changed()
    go('home')
  }
  function remove() {
    if (!profile || !data || typed !== profile.name) return
    void run(async () => {
      await removeLocalProfile(profile.id, typed, data.revision)
      if (profile.id === 'primary') clearBackupReminder()
      const startup = useStartupPreference.getState()
      if (startup.preferred?.profileId === profile.id) startup.select(null)
      setData(undefined)
      installed()
    })
  }
  function remember() {
    if (!choice || !picked) return
    void run(async () => {
      await setServerDefault(choice.id, picked.id, choice.revision)
      await refreshServers()
      reload()
      go('home')
    })
  }
  const intro = (
    <p>
      You can use a different profile on each server. Linking a profile keeps your other accounts
      here.
    </p>
  )
  const receive = (
    <div className="local-actions" data-count={profiles.length ? 2 : 3}>
      <button className="button primary" onClick={() => go('join')}>
        Link this computer
      </button>
      <button className="button secondary" onClick={() => go('restore')}>
        Restore from backup
      </button>
      {!profiles.length && (
        <button className="button secondary" onClick={() => go('create')}>
          Create profile
        </button>
      )}
    </div>
  )
  const cancel = (
    <button type="button" className="button secondary" disabled={busy} onClick={back}>
      Cancel
    </button>
  )
  const connected = profile?.connected.map(
    (id) => profile.memberships.find((m) => m.serverId === id)?.name ?? id,
  )
  const last = profiles.length === 1
  return (
    <TaskHeadingLevel.Provider value={2}>
      <section className="profile-settings local-profiles">
        <div
          className="profile-settings-content"
          ref={container}
          onKeyDown={(event) => {
            if (event.key === 'Escape' && !busy && ['remove', 'choose', 'create'].includes(page)) {
              event.preventDefault()
              event.stopPropagation()
              back()
            }
          }}
        >
          {error && <p role="alert">{error}</p>}
          {!data ? (
            error ? (
              <button
                className="button secondary"
                onClick={() => {
                  setError('')
                  reload()
                }}
              >
                Try again
              </button>
            ) : (
              <p role="status">Opening your profiles…</p>
            )
          ) : (
            <>
              {page === 'home' &&
                (profiles.length ? (
                  <div className="local-page">
                    <h2 tabIndex={-1}>Profiles on this computer</h2>
                    {intro}
                    <div className="local-rows">
                      {profiles.map((p) => (
                        <ProfileRow
                          key={p.id}
                          profile={p}
                          distinguish={duplicateName(p)}
                          current={current === p.id}
                          detail={summary(p)}
                          action="Manage"
                          onClick={() => {
                            onSelect(p.id)
                            go('manage')
                          }}
                        />
                      ))}
                      {multi.map((s) => {
                        const selection = s.profileSelection!
                        const saved = selection.memberships.find(
                          (m) => m.profileId === selection.defaultId,
                        )
                        return (
                          <div key={s.id} className="local-row local-next">
                            <div>
                              <strong>{s.localName || s.label}</strong>
                              <p>
                                {saved
                                  ? 'Next connection  ·  @' + saved.username
                                  : 'Choose a profile for your next connection.'}
                              </p>
                            </div>
                            <button
                              className="button secondary"
                              onClick={() => {
                                setChoice({
                                  id: s.id,
                                  name: s.localName || s.label,
                                  revision: selection.revision,
                                })
                                go('choose')
                              }}
                            >
                              {saved ? 'Change' : 'Choose'}
                            </button>
                          </div>
                        )
                      })}
                    </div>
                    <footer>{receive}</footer>
                  </div>
                ) : (
                  <div className="local-page">
                    <h2 tabIndex={-1}>Profile and devices</h2>
                    <p>Choose how to add a profile to this computer.</p>
                    {receive}
                  </div>
                ))}
              {page === 'create' && (
                <form
                  className="local-page"
                  onSubmit={(e) => {
                    e.preventDefault()
                    void run(async () => {
                      await createLocalProfile(typed.trim())
                      installed()
                    })
                  }}
                >
                  <h2 tabIndex={-1}>Create profile</h2>
                  <label>
                    Profile name
                    <input
                      value={typed}
                      onChange={(e) => setTyped(e.target.value)}
                      maxLength={64}
                      autoComplete="off"
                      required
                    />
                  </label>
                  <footer>
                    {cancel}
                    <button className="button primary" disabled={busy || !typed.trim()}>
                      Create profile
                    </button>
                  </footer>
                </form>
              )}
              {page === 'choose' && choice && (
                <div className="local-page">
                  <h2 tabIndex={-1}>Account for {choice.name}</h2>
                  <p>
                    {picked
                      ? 'Your current connection stays as it is.'
                      : 'Choose a profile for your next connection. Each account has its own permissions and history.'}
                  </p>
                  <div className="local-rows">
                    {accounts(profiles, choice.id).map(({ profile: p, username }) => (
                      <ProfileRow
                        key={p.id}
                        profile={p}
                        distinguish={duplicateName(p)}
                        detail={accountDetail(p.id, username)}
                        selected={picked?.id === p.id}
                        action={picked?.id === p.id ? 'Selected' : 'Choose'}
                        onClick={() => setPicked(p)}
                      />
                    ))}
                  </div>
                  <p>You can change this later in Profile and devices.</p>
                  <footer>
                    {cancel}
                    {picked && (
                      <button className="button primary" disabled={busy} onClick={remember}>
                        Use {picked.name}
                      </button>
                    )}
                  </footer>
                </div>
              )}
              {page === 'join' && (
                <DevicePairing
                  source={false}
                  manage
                  onInstalling={onInstalling}
                  onClose={back}
                  onChooseRelay={() => openSettings('sync')}
                  onLinked={installed}
                />
              )}
              {page === 'restore' && (
                <ProfileBackup
                  initialMode="restore"
                  manage
                  onCancel={back}
                  onInstalling={onInstalling}
                  onDone={installed}
                />
              )}
              {profile && (
                <>
                  {page === 'manage' && (
                    <div className="local-page">
                      <div className="local-identity">
                        <ProfileImage {...profile} />
                        <div>
                          <h2 tabIndex={-1}>{profile.name}</h2>
                          <p>{profile.devices.join(' and ') || 'This computer'}</p>
                        </div>
                      </div>
                      {profile.memberships.length > 0 && (
                        <div className="local-memberships">
                          {profile.memberships.map((m) => (
                            <div key={m.serverId}>
                              <strong>{m.name}</strong>
                              <span>@{m.username}</span>
                            </div>
                          ))}
                        </div>
                      )}
                      <nav aria-label="Profile settings">
                        {(Object.keys(tasks) as (keyof typeof tasks)[]).map((task) => (
                          <button
                            key={task}
                            data-task={task}
                            onClick={() => {
                              if (task === 'edit') edits.reset()
                              go(task)
                            }}
                          >
                            <strong>{tasks[task]}</strong>
                            <ChevronRight size={18} />
                          </button>
                        ))}
                      </nav>
                      <footer>
                        <div className="local-actions" data-count="2">
                          <button className="button secondary" onClick={back}>
                            Back
                          </button>
                          <button
                            className="button secondary local-danger"
                            onClick={() => go('remove')}
                          >
                            Remove from this computer
                          </button>
                        </div>
                      </footer>
                    </div>
                  )}
                  {page === 'remove' && (
                    <div className="local-page">
                      <h2 tabIndex={-1}>Remove {profile.name} here?</h2>
                      <p>
                        This removes the profile and its sign-in keys from this computer. It won’t
                        delete your server accounts or stored copies.
                      </p>
                      {connected?.length ? (
                        <>
                          <div className="local-warning">
                            <strong>Connected to {connected.join(', ')}</strong>
                            <p>
                              Disconnect before removing this profile. Your call stays active until
                              you choose to leave.
                            </p>
                          </div>
                          <footer>
                            <button className="button secondary" onClick={back}>
                              Back to profile
                            </button>
                          </footer>
                        </>
                      ) : (
                        <>
                          <div className="local-warning">
                            <strong>
                              {last
                                ? 'Last profile on this computer'
                                : profile.unsynced
                                  ? 'Changes haven’t synced'
                                  : 'Remove only on this computer'}
                            </strong>
                            <p>
                              {last &&
                                'Without a backup or another linked device, you could lose access to this profile. '}
                              {profile.unsynced && 'Changes saved only here will be lost. '}This
                              won’t revoke this device or remove another copy.
                            </p>
                          </div>
                          <button
                            className="button secondary local-backup"
                            onClick={() => go('backupFirst')}
                            disabled={busy}
                          >
                            Back up first
                          </button>
                          <label>
                            Type {profile.name} to confirm
                            <input
                              autoComplete="off"
                              value={typed}
                              onChange={(e) => setTyped(e.target.value)}
                              disabled={busy}
                            />
                          </label>
                          <footer>
                            {cancel}
                            <button
                              className="button primary"
                              disabled={busy || typed !== profile.name}
                              onClick={remove}
                            >
                              Remove locally
                            </button>
                          </footer>
                        </>
                      )}
                    </div>
                  )}
                  {page === 'edit' && (
                    <ProfileEditor
                      name={profile.name}
                      profileId={profile.id}
                      edits={edits}
                      devicesLabel={profile.devices.join(' and ')}
                      onSaved={changed}
                      onBack={back}
                      focusName={focusName}
                    />
                  )}
                  {(page === 'backup' ||
                    page === 'backupFirst' ||
                    page === 'pair' ||
                    page === 'devices') && (
                    <button className="profile-back" onClick={() => requestSettingsLeave(back)}>
                      <ArrowLeft size={18} />
                      Back to {profile.name}
                    </button>
                  )}
                  {page === 'pair' && (
                    <DevicePairing
                      source
                      profileId={profile.id}
                      onClose={back}
                      onChooseRelay={() => {
                        onSelect(profile.id)
                        openSettings('sync')
                      }}
                      onLinked={installed}
                    />
                  )}
                  {page === 'devices' && (
                    <DeviceList profileId={profile.id} onManageBackup={() => go('backup')} />
                  )}
                  {(page === 'backup' || page === 'backupFirst') && (
                    <ProfileBackup profileId={profile.id} onCancel={back} />
                  )}
                </>
              )}
            </>
          )}
        </div>
      </section>
    </TaskHeadingLevel.Provider>
  )
}
