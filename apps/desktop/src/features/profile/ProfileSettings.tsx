import { useEffect, useRef, useState, type FormEvent } from 'react'
import { ArrowLeft, ChevronRight, X } from 'lucide-react'
import { getSnapshot } from '../../lib/api'
import { useAppStore } from '../../store/app-store'
import { createLocalProfile, getLocalProfile } from '../onboarding/localProfile'
import { friendlyError } from '../onboarding/validation'
import { AccountLinking } from './AccountLinking'
import { DeviceList } from './DeviceList'
import { SyncServers } from './SyncServers'
import { ProfileBackup } from './ProfileBackup'
import { DevicePairing } from './pairing/DevicePairing'
import { ProfileEditor } from './ProfileEditor'
import type { ProfileEdits } from './useProfileEdits'
import { TaskHeadingLevel } from './headingLevel'
import { refreshProfileDetails } from './details'
import { openSettings, requestSettingsLeave } from '../settings/navigation'
import './profile-settings.css'

async function refreshMemberships() {
  const snapshot = await getSnapshot()
  useAppStore.getState().hydrate(snapshot.servers)
}

function profileInstalled() {
  void refreshProfileDetails().catch(() => {})
  // Switching settings pages can dismiss the success screen before Continue.
  void refreshMemberships().catch(() => {})
}

/** Focus the task heading on a nested Settings page, or its content while it loads. */
function focusTask(content: HTMLElement | null) {
  const task = content?.querySelector<HTMLElement>('h2[tabindex]')
  ;(task ?? content)?.focus()
}

type Section = 'home' | 'accounts' | 'sync' | 'backup' | 'restore' | 'pair' | 'join' | 'devices'

const destinations = (name: string) =>
  [
    {
      section: 'pair',
      title: 'Link a device',
      hint: `Use ${name} on another computer.`,
    },
    {
      section: 'devices',
      title: 'Devices',
      hint: 'See and remove computers that use this profile.',
    },
    {
      section: 'accounts',
      title: 'Link existing accounts',
      hint: 'Keep your memberships, messages and roles.',
    },
    {
      section: 'sync',
      title: 'Sync servers',
      hint: 'Choose a community to store an encrypted copy of your profile.',
    },
    {
      section: 'backup',
      title: 'Manage backup',
      hint: `Save a backup file and recovery words for ${name}.`,
    },
  ] as const

export function ProfileSettings({
  initialSection = 'home',
  embedded = false,
  title = 'Profile and devices',
  edits,
  focusName,
  onInstalling,
  invitation,
  close,
  onRestored,
}: {
  embedded?: boolean
  /** Settings names the section, or the device profile when opened from the avatar card. */
  title?: string
  edits?: ProfileEdits
  focusName?: boolean
  onInstalling?: (busy: boolean) => void
  initialSection?: 'home' | 'restore' | 'join' | 'pair' | 'backup' | 'devices'
  invitation?: string
  close: () => void
  onRestored?: (name: string) => void
}) {
  const [section, setSection] = useState<Section>(initialSection)
  const [name, setName] = useState<string | null>()
  const [draft, setDraft] = useState('')
  const [pending, setPending] = useState(false)
  const [installing, setInstalling] = useState(false)
  const [error, setError] = useState('')
  const dialog = useRef<HTMLDialogElement>(null)
  const content = useRef<HTMLDivElement>(null)
  const heading = useRef<HTMLHeadingElement>(null)
  const lastSection = useRef<Section>(initialSection)
  // In Settings, the window focuses the page heading; a link straight to a task focuses that task.
  const mountFocus = useRef(embedded ? (initialSection === 'home' ? null : 'task') : 'dialog')
  useEffect(() => {
    const trigger = document.activeElement
    const modal = dialog.current
    let active = true
    modal?.showModal()
    if (mountFocus.current === 'dialog') heading.current?.focus()
    else if (mountFocus.current === 'task') focusTask(content.current)
    void getLocalProfile()
      .then((profile) => {
        if (active) setName(profile)
      })
      .catch((e: unknown) => {
        if (active) setError(friendlyError(e))
      })
    return () => {
      active = false
      modal?.close()
      if (modal && trigger instanceof HTMLElement && trigger.isConnected) trigger.focus()
    }
  }, [])
  useEffect(() => {
    if (lastSection.current === section) return
    if (section === 'home') {
      const trigger = content.current?.querySelector<HTMLButtonElement>(
        `[data-destination="${lastSection.current}"]`,
      )
      const target = trigger ?? heading.current
      target?.focus()
    } else if (embedded) focusTask(content.current)
    else (heading.current ?? content.current)?.focus()
    lastSection.current = section
  }, [section, embedded])
  useEffect(() => {
    // A task that waited for the profile gains its heading once the profile loads.
    if (embedded && section !== 'home' && document.activeElement === content.current)
      focusTask(content.current)
  }, [embedded, section, name])
  async function create(event: FormEvent) {
    event.preventDefault()
    setPending(true)
    setError('')
    try {
      setName(await createLocalProfile(draft.trim()))
    } catch (e) {
      setError(friendlyError(e))
    } finally {
      setPending(false)
    }
  }
  async function restored(profileName: string, dismiss = false) {
    setName(profileName)
    void refreshProfileDetails().catch(() => {})
    try {
      await refreshMemberships()
    } catch (e) {
      setError(friendlyError(e))
      return
    }
    if (onRestored) onRestored(profileName)
    else if (dismiss) close()
    else setSection('home')
  }
  async function dismiss(back = false) {
    if (installing) return
    if (section === 'restore' || (section === 'join' && name === null)) {
      // Closing the success screen should also reveal restored memberships.
      try {
        const current = await getLocalProfile()
        if (current) {
          await restored(current, !back)
          return
        }
      } catch (e) {
        setError(friendlyError(e))
      }
    }
    if (back) setSection('home')
    else close()
  }
  const goToSync = () => (embedded ? openSettings('sync') : setSection('sync'))
  const backLabel =
    title === 'Profile and devices' ? 'Back to profile and devices' : `Back to ${title}`
  const body = (
    <>
      {embedded && section === 'home' && (
        <h2 ref={heading} className="settings-page-title" tabIndex={-1}>
          {title}
        </h2>
      )}
      {(!embedded || section !== 'home') && (
        <header>
          {section !== 'home' && (embedded || initialSection === 'home') && (
            <button
              type="button"
              className="profile-back"
              aria-label={embedded ? backLabel : 'Back to profile and devices'}
              disabled={installing}
              onClick={() => requestSettingsLeave(() => void dismiss(true))}
            >
              <ArrowLeft size={18} />
              {embedded && title}
            </button>
          )}
          {!embedded && (
            <h2 ref={heading} id="profile-settings-title" tabIndex={-1}>
              Profile and devices
            </h2>
          )}
          {!embedded && (
            <button
              type="button"
              className="profile-close"
              disabled={installing}
              aria-label="Close profile settings"
              onClick={() => requestSettingsLeave(() => void dismiss())}
            >
              <X size={19} />
            </button>
          )}
        </header>
      )}
      <div className="profile-settings-content" ref={content} tabIndex={-1}>
        {error && <p role="alert">{error}</p>}
        {section === 'restore' && (
          <ProfileBackup
            initialMode="restore"
            onInstalled={embedded ? profileInstalled : undefined}
            onCancel={initialSection === 'restore' ? close : () => setSection('home')}
            onDone={(value) => void restored(value)}
          />
        )}
        {section === 'home' && name === undefined && !error && (
          <p role="status">Opening your profile…</p>
        )}
        {section === 'home' && name === null && (
          <form onSubmit={(e) => void create(e)}>
            <p>Create a local profile to bring your server accounts together.</p>
            <label>
              Profile name
              <input
                autoComplete="off"
                required
                maxLength={64}
                value={draft}
                onChange={(e) => setDraft(e.target.value)}
              />
            </label>
            <div className="profile-actions">
              <button className="button primary" disabled={pending || !draft.trim()}>
                Create profile
              </button>
              <button
                className="button secondary"
                type="button"
                data-destination="join"
                onClick={() => setSection('join')}
              >
                Link this computer
              </button>
              <button
                className="button secondary"
                type="button"
                data-destination="restore"
                onClick={() => setSection('restore')}
              >
                Restore from backup
              </button>
            </div>
          </form>
        )}
        {section === 'home' && name && (
          <>
            {edits ? (
              <ProfileEditor name={name} edits={edits} focusName={focusName} />
            ) : (
              <p className="profile-owner">
                Your profile <strong>{name}</strong>
              </p>
            )}
            <nav aria-label="Profile settings">
              {destinations(edits?.saved?.name ?? name)
                .filter((item) => !embedded || item.section !== 'sync')
                .map((item) => (
                  <button
                    key={item.section}
                    data-destination={item.section}
                    type="button"
                    onClick={() => setSection(item.section)}
                  >
                    <span>
                      <strong>{item.title}</strong>
                      <small>{item.hint}</small>
                    </span>
                    <ChevronRight size={18} />
                  </button>
                ))}
            </nav>
          </>
        )}
        {section === 'join' && name === undefined && !error && (
          <p role="status">Opening your profile…</p>
        )}
        {(section === 'pair' || (section === 'join' && name !== undefined)) && (
          <DevicePairing
            source={section === 'pair'}
            onInstalled={embedded ? profileInstalled : undefined}
            invitation={invitation}
            onInstalling={(busy) => {
              setInstalling(busy)
              onInstalling?.(busy)
            }}
            onChooseRelay={goToSync}
            onClose={close}
            onLinked={(value) => void restored(value)}
          />
        )}
        {section === 'accounts' && <AccountLinking />}
        {section === 'devices' && <DeviceList onManageBackup={() => setSection('backup')} />}
        {section === 'sync' && <SyncServers onManageBackup={() => setSection('backup')} />}
        {section === 'backup' && <ProfileBackup onCancel={() => setSection('home')} />}
      </div>
    </>
  )
  if (embedded)
    return (
      <section className="profile-settings">
        <TaskHeadingLevel.Provider value={2}>{body}</TaskHeadingLevel.Provider>
      </section>
    )
  return (
    <dialog
      className="profile-settings"
      ref={dialog}
      aria-labelledby="profile-settings-title"
      onCancel={(e) => {
        if (e.target !== e.currentTarget) return
        e.preventDefault()
        e.stopPropagation()
        requestSettingsLeave(() => void dismiss())
      }}
    >
      {body}
    </dialog>
  )
}
