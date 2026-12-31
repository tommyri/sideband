import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { Fragment } from 'react'
import { Settings, X } from 'lucide-react'
import { useProfileEdits } from '../profile/useProfileEdits'
import { SettingsLeaveGuard } from './SettingsLeaveGuard'
import { ProfileManager } from '../profile/ProfileManager'
import { ProfileSettings } from '../profile/ProfileSettings'
import { SyncServers } from '../profile/SyncServers'
import { TaskHeadingLevel } from '../profile/headingLevel'
import { AudioSettings } from './audio/AudioSettings'
import { ShortcutSettings } from './shortcuts/ShortcutSettings'
import { NotificationSettings } from '../notifications/NotificationSettings'
import { StatsPrivacy } from '../stats/StatsPrivacy'
import { ClosingSettings } from '../startup/ClosingSettings'
import { StartupSettings } from '../startup/StartupSettings'
import { ActivitySettings } from '../activity/ActivitySettings'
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
import { ToastRegion } from '../../components/Toast'
import { openAdmin, useAdmin } from './useAdmin'
import { adminTools } from './adminPermissions'
import './settings.css'
import './settings-switch.css'

const groups: Partial<Record<SettingsSection, string>> = {
  profile: 'Account',
  audio: 'Preferences',
  updates: 'Support',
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
  /** What fills the Notifications page for now, such as making a sound pack. */
  const [task, setTask] = useState<string>()
  const availableUpdate = useUpdates((state) => state.status?.version)
  const installingUpdate = useUpdates((state) => state.busy === 'install')
  const locked = installing || installingUpdate
  const server = useAppStore((s) => s.servers.find((v) => v.id === s.selectedServerId))
  const view = useVoiceStore((s) => (server ? s.views[server.id] : undefined))
  const admin = useAdmin((s) => !!s.open)
  const first = adminTools(view)[0]
  const administer = () => {
    if (server && view && first)
      openAdmin({ server: server.id, selected: server.id, view, initial: first.tool })
  }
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
    <dialog
      ref={dialog}
      className="settings-window"
      data-asks=""
      aria-hidden={admin || undefined}
      aria-labelledby="settings-window-title"
      onCancel={(event) => {
        if (event.target !== event.currentTarget) return
        event.preventDefault()
        close()
      }}
    >
      <header className="settings-titlebar">
        <h1 id="settings-window-title">Settings</h1>
        <button
          className="button secondary settings-close"
          disabled={locked || profileEdits.busy}
          aria-label="Close settings"
          onClick={close}
        >
          <X size={18} />
        </button>
      </header>
      <div className="settings-layout">
        <nav className="settings-navigation" aria-label="Settings sections">
          {allowed.map((key) => {
            const group = groups[key]
            return (
              <Fragment key={key}>
                {group && <h2>{group}</h2>}
                <button
                  disabled={locked}
                  aria-description={
                    key === 'updates' && availableUpdate
                      ? 'Update available: ' + availableUpdate
                      : undefined
                  }
                  aria-current={key === section ? 'page' : undefined}
                  onClick={() => openSettings(key)}
                >
                  {sections[key]}
                  {key === 'updates' && availableUpdate && (
                    <span className="update-indicator" aria-hidden="true" />
                  )}
                </button>
              </Fragment>
            )
          })}
          {first && (
            <button
              className="settings-admin-link"
              aria-label="Server administration"
              disabled={locked || server?.status.kind !== 'connected'}
              onClick={administer}
            >
              <Settings size={17} aria-hidden="true" /> Administration
            </button>
          )}
        </nav>
        <label className="settings-picker">
          Settings section
          <select
            aria-description={availableUpdate ? 'Update available: ' + availableUpdate : undefined}
            value={section}
            disabled={locked}
            onChange={(e) =>
              e.target.value === 'admin'
                ? administer()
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
              {(section === 'notifications' && task) || sections[section]}
              {(section === 'display' ||
                section === 'activity' ||
                section === 'privacy' ||
                section === 'startup') && (
                <span className="display-device">
                  {section === 'privacy' ? 'On this device' : 'Saved automatically'}
                </span>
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
          {section === 'notifications' && (
            <NotificationSettings close={close} atServer={route.atServer} onTask={setTask} />
          )}
          {section === 'display' && <DisplaySettings />}
          {section === 'activity' && <ActivitySettings />}
          {section === 'privacy' && (
            <>
              <PrivacySettings />
              <StatsPrivacy key={visit} focus={route.focusStats} />
            </>
          )}
          {section === 'startup' && (
            <>
              <StartupSettings />
              <ClosingSettings />
            </>
          )}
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
      {/* The window's own region is behind this dialog. */}
      <ToastRegion above={() => null} />
    </dialog>
  )
}
