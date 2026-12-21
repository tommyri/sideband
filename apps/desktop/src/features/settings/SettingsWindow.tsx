import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import {
  Bell,
  CircleQuestionMark,
  Download,
  Keyboard,
  Monitor,
  LockKeyhole,
  Headphones,
  Cloud,
  Shield,
  UserRound,
} from 'lucide-react'
import { useProfileEdits } from '../profile/useProfileEdits'
import { SettingsLeaveGuard } from './SettingsLeaveGuard'
import { ProfileManager } from '../profile/ProfileManager'
import { ProfileSettings } from '../profile/ProfileSettings'
import { SyncServers } from '../profile/SyncServers'
import { TaskHeadingLevel } from '../profile/headingLevel'
import { AudioSettings } from './audio/AudioSettings'
import { ShortcutSettings } from './shortcuts/ShortcutSettings'
import { NotificationSettings } from '../notifications/NotificationSettings'
import { StartupSettings } from '../startup/StartupSettings'
import { DisplaySettings, PrivacySettings } from '../display/DisplaySettings'
import { HelpSettings } from '../help/HelpSettings'
import { TestingPanel, type GuidedTests } from '../testing/TestingPanel'
import { UpdatesPanel } from '../updates/UpdatesPanel'
import { useUpdates } from '../updates/store'
import { getLocalProfile } from '../onboarding/localProfile'
import { friendlyError } from '../onboarding/validation'
import { useAppStore } from '../../store/app-store'
import { useVoiceStore } from '../voice/store'
import {
  closeSettings,
  openSettings,
  sections,
  useSettings,
  type SettingsSection,
} from './navigation'
import { AdminWindow } from './AdminWindow'
import { adminTools } from './adminPermissions'
import './settings.css'

function StartupIcon({ size }: { size: number }) {
  return <img src="/brand/sideband-mark.svg" width={size} height={size} alt="" />
}

const icons = {
  profile: UserRound,
  sync: Cloud,
  audio: Headphones,
  shortcuts: Keyboard,
  notifications: Bell,
  display: Monitor,
  privacy: LockKeyhole,
  startup: StartupIcon,
  updates: Download,
  help: CircleQuestionMark,
}

function SyncPage({ profileId }: { profileId?: string }) {
  const [profile, setProfile] = useState<string | null>()
  const [error, setError] = useState('')
  // Sync activity is a nested task: it replaces the page heading below the way back.
  const [activity, setActivity] = useState(false)
  useEffect(() => {
    let live = true
    void getLocalProfile().then(
      (value) => {
        if (live) setProfile(value)
      },
      (e) => {
        if (live) setError(friendlyError(e))
      },
    )
    return () => {
      live = false
    }
  }, [])
  return (
    <div className="settings-page">
      {!activity && !profile && (
        <h2 className="settings-page-title" tabIndex={-1}>
          {sections.sync}
        </h2>
      )}
      {error ? (
        <p role="alert">{error}</p>
      ) : profile === undefined ? (
        <p role="status">Opening sync settings…</p>
      ) : profile === null ? (
        <>
          <h3>Start with a profile</h3>
          <p>
            Create a profile or link this computer to an existing one. Then you can choose a server
            for your encrypted copy.
          </p>
          <div className="settings-actions">
            <button className="button primary" onClick={() => openSettings('profile')}>
              Create a profile
            </button>
            <button
              className="button secondary"
              onClick={() => openSettings('profile', { profileSection: 'join' })}
            >
              Use an existing profile
            </button>
          </div>
        </>
      ) : (
        <TaskHeadingLevel.Provider value={2}>
          <SyncServers
            key={profileId}
            profileId={profileId}
            activity={activity}
            onActivity={setActivity}
            onManageBackup={() => openSettings('profile', { profileSection: 'backup', profileId })}
          />
        </TaskHeadingLevel.Provider>
      )}
    </div>
  )
}

export function SettingsWindow() {
  return <TestingPanel>{(tests) => <SettingsRoute guidedTests={tests} />}</TestingPanel>
}

function SettingsRoute({ guidedTests }: { guidedTests: GuidedTests }) {
  const route = useSettings((state) => state.route)
  if (!route) return null
  // Keep recovery words mounted even if the conversation goes away. The
  // standalone profile dialog has already guarded the exit when close runs.
  if (route.backupFromChat)
    return (
      <ProfileSettings
        initialSection="backup"
        close={() => useSettings.setState({ route: null })}
      />
    )
  return <WindowContents route={route} guidedTests={guidedTests} />
}

function WindowContents({
  route,
  guidedTests,
}: {
  guidedTests: GuidedTests
  route: NonNullable<ReturnType<typeof useSettings.getState>['route']>
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const content = useRef<HTMLDivElement>(null)
  const profileEdits = useProfileEdits()
  const [managedProfile, setManagedProfile] = useState(route.profileId)
  const visit = useSettings((state) => state.visit)
  const [installing, setInstalling] = useState(false)
  const availableUpdate = useUpdates((state) => state.status?.version)
  const installingUpdate = useUpdates((state) => state.busy === 'install')
  const locked = installing || installingUpdate
  const server = useAppStore((s) => s.servers.find((v) => v.id === s.selectedServerId))
  const view = useVoiceStore((s) => (server ? s.views[server.id] : undefined))
  const [admin, setAdmin] = useState(false)
  if (admin && (!server || !view)) setAdmin(false)
  const first = adminTools(view)[0]
  const allowed = Object.keys(sections) as SettingsSection[]
  const section = route.section
  useLayoutEffect(() => {
    const trigger = document.activeElement
    const element = dialog.current
    element?.showModal()
    // Profile and devices renders its own heading: the section, or the task a link opened.
    content.current?.querySelector<HTMLElement>('h2[tabindex]')?.focus()
    return () => {
      element?.close()
      if (trigger instanceof HTMLElement && trigger.isConnected)
        trigger.focus({ preventScroll: true })
      if (document.activeElement !== trigger)
        Array.from(
          document.querySelectorAll<HTMLElement>(
            '.dock-settings,.rail-avatar,.room-toolbar [aria-label="Channels"]',
          ),
        )
          .find((control) => control.getClientRects().length)
          ?.focus()
    }
  }, [])
  const close = () => {
    if (!locked) closeSettings()
  }
  return (
    <>
      <dialog
        ref={dialog}
        className="settings-window"
        aria-hidden={admin || undefined}
        aria-labelledby="settings-window-title"
        onCancel={(event) => {
          if (event.target !== event.currentTarget) return
          event.preventDefault()
          close()
        }}
      >
        <header className="settings-titlebar">
          <h1 id="settings-window-title">
            {section === 'startup' ? 'Personal settings' : 'Settings'}
          </h1>
          <button
            className="button secondary settings-close"
            disabled={locked || profileEdits.busy}
            aria-label="Close settings"
            onClick={close}
          >
            Close
          </button>
        </header>
        <div className="settings-layout">
          <nav className="settings-navigation" aria-label="Settings sections">
            {allowed.map((key) => {
              const Icon = icons[key]
              return (
                <button
                  key={key}
                  disabled={locked}
                  aria-description={
                    key === 'updates' && availableUpdate
                      ? 'Update available: ' + availableUpdate
                      : undefined
                  }
                  aria-current={key === section ? 'page' : undefined}
                  onClick={() => openSettings(key)}
                >
                  <Icon size={17} aria-hidden="true" />
                  {sections[key]}
                  {key === 'updates' && availableUpdate && (
                    <span className="update-indicator" aria-hidden="true" />
                  )}
                </button>
              )
            })}
            {first && (
              <button
                className="settings-admin-link"
                disabled={locked || server?.status.kind !== 'connected'}
                onClick={() => setAdmin(true)}
              >
                <Shield size={17} aria-hidden="true" /> Server administration
              </button>
            )}
          </nav>
          <label className="settings-picker">
            Settings section
            <select
              aria-description={
                availableUpdate ? 'Update available: ' + availableUpdate : undefined
              }
              value={section}
              disabled={locked}
              onChange={(e) =>
                e.target.value === 'admin'
                  ? setAdmin(true)
                  : openSettings(e.target.value as SettingsSection)
              }
            >
              {allowed.map((key) => (
                <option key={key} value={key}>
                  {sections[key]}
                </option>
              ))}
              {first && (
                <option value="admin" disabled={server?.status.kind !== 'connected'}>
                  Server administration
                </option>
              )}
            </select>
          </label>
          <div className="settings-content" key={section} ref={content}>
            {section !== 'profile' && section !== 'sync' && section !== 'audio' && (
              <h2 tabIndex={-1}>
                {sections[section]}
                {(section === 'display' || section === 'privacy' || section === 'startup') && (
                  <span className="display-device">On this device</span>
                )}
              </h2>
            )}
            {section === 'profile' && (
              <ProfileManager
                key={visit}
                profileId={profileEdits.dirty ? profileEdits.profileId : managedProfile}
                onSelect={setManagedProfile}
                initial={
                  profileEdits.dirty
                    ? 'edit'
                    : route.profileSection === 'device'
                      ? 'manage'
                      : route.profileSection
                }
                edits={profileEdits}
                focusName={route.focusProfileName}
                onInstalling={setInstalling}
              />
            )}
            {section === 'sync' && (
              <SyncPage profileId={managedProfile ?? server?.connectedProfileId} />
            )}
            {section === 'audio' && (
              <AudioSettings
                close={close}
                initialFocus={route.audioFocus}
                audioDevices={route.audioDevices}
              />
            )}
            {section === 'shortcuts' && <ShortcutSettings close={close} />}
            {section === 'notifications' && <NotificationSettings close={close} />}
            {section === 'display' && <DisplaySettings />}
            {section === 'privacy' && <PrivacySettings />}
            {section === 'startup' && <StartupSettings />}
            {section === 'updates' && <UpdatesPanel />}
            {section === 'help' && <HelpSettings guidedTests={guidedTests} />}
          </div>
        </div>
        {(profileEdits.dirty || profileEdits.busy) && (
          <SettingsLeaveGuard
            kind="profile"
            locked={profileEdits.busy}
            onReturn={() => openSettings('profile', { focusProfileName: true })}
          />
        )}
      </dialog>
      {admin && server && view && (
        <AdminWindow
          initial={first?.tool ?? 'server'}
          summary={server}
          view={view}
          close={() => setAdmin(false)}
        />
      )}
    </>
  )
}
