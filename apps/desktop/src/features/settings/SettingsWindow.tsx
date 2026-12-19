import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import {
  Bell,
  CircleQuestionMark,
  ChevronRight,
  Download,
  Keyboard,
  Monitor,
  Headphones,
  Cloud,
  Shield,
  UserRound,
} from 'lucide-react'
import { useProfileEdits } from '../profile/useProfileEdits'
import { SettingsLeaveGuard } from './SettingsLeaveGuard'
import { useProfileDetails } from '../profile/details'
import { ProfileSettings } from '../profile/ProfileSettings'
import { SyncServers } from '../profile/SyncServers'
import { TaskHeadingLevel } from '../profile/headingLevel'
import { AudioSettings } from './audio/AudioSettings'
import { ShortcutSettings } from './shortcuts/ShortcutSettings'
import { NotificationSettings } from '../notifications/NotificationSettings'
import { StartupSettings } from '../startup/StartupSettings'
import { DisplaySettings } from '../display/DisplaySettings'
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
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import type { ServerView } from '../../lib/generated/ServerView'
import { AdminDialog } from './AdminTools'
import { EmojiAdmin } from '../admin/emoji/EmojiAdmin'
import { adminTools, type AdminTool } from './adminPermissions'
import './settings.css'
import { serverName } from '../../lib/serverName'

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
  startup: StartupIcon,
  updates: Download,
  help: CircleQuestionMark,
  admin: Shield,
}

function SyncPage() {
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
      {!activity && (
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
              Link this computer
            </button>
          </div>
        </>
      ) : (
        <TaskHeadingLevel.Provider value={2}>
          <SyncServers
            activity={activity}
            onActivity={setActivity}
            onManageBackup={() => openSettings('profile', { profileSection: 'backup' })}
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
  const deviceName = useProfileDetails((s) => s.profile?.name)
  const visit = useSettings((state) => state.visit)
  const [installing, setInstalling] = useState(false)
  const availableUpdate = useUpdates((state) => state.status?.version)
  const installingUpdate = useUpdates((state) => state.busy === 'install')
  const locked = installing || installingUpdate
  const server = useAppStore((s) => s.servers.find((v) => v.id === s.selectedServerId))
  const view = useVoiceStore((s) => (server ? s.views[server.id] : undefined))
  const available = adminTools(view)
  const allowed = (Object.keys(sections) as SettingsSection[]).filter(
    (key) => key !== 'admin' || available.length > 0,
  )
  const section = route.section === 'admin' && !available.length ? 'profile' : route.section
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
                className={key === 'admin' ? 'settings-admin-link' : undefined}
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
        </nav>
        <label className="settings-picker">
          Settings section
          <select
            aria-description={availableUpdate ? 'Update available: ' + availableUpdate : undefined}
            value={section}
            disabled={locked}
            onChange={(e) => openSettings(e.target.value as SettingsSection)}
          >
            {allowed.map((key) => (
              <option key={key} value={key}>
                {sections[key]}
              </option>
            ))}
          </select>
        </label>
        <div className="settings-content" key={section} ref={content}>
          {section !== 'profile' && section !== 'sync' && section !== 'admin' && (
            <h2 tabIndex={-1}>
              {sections[section]}
              {(section === 'display' || section === 'startup') && (
                <span className="display-device">On this device</span>
              )}
            </h2>
          )}
          {section === 'profile' && (
            <ProfileSettings
              embedded
              title={
                route.profileSection === 'device' && deviceName
                  ? `Device profile · ${deviceName}`
                  : sections.profile
              }
              edits={profileEdits}
              focusName={route.focusProfileName}
              key={visit}
              initialSection={
                route.profileSection === 'device' ? 'home' : (route.profileSection ?? 'home')
              }
              onInstalling={setInstalling}
              close={close}
            />
          )}
          {section === 'sync' && <SyncPage />}
          {section === 'audio' && <AudioSettings close={close} initialFocus={route.audioFocus} />}
          {section === 'shortcuts' && <ShortcutSettings close={close} />}
          {section === 'notifications' && <NotificationSettings close={close} />}
          {section === 'display' && <DisplaySettings />}
          {section === 'startup' && <StartupSettings />}
          {section === 'updates' && <UpdatesPanel />}
          {section === 'help' && <HelpSettings guidedTests={guidedTests} />}
          {section === 'admin' && server && view && (
            <ServerAdministration
              key={`${server.id}:${view.ownUserId}`}
              server={server}
              view={view}
            />
          )}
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
  )
}

function ServerAdministration({ server, view }: { server: ServerSummary; view: ServerView }) {
  const [tool, setTool] = useState<AdminTool | null>(null)
  // Emoji is a page in place of this list, below the way back to it.
  const [page, setPage] = useState<'emoji' | null>(null)
  const emojiRow = useRef<HTMLButtonElement>(null)
  const heading = useRef<HTMLHeadingElement>(null)
  const returning = useRef(false)
  const wasNested = useRef(false)
  const tools = adminTools(view)
  const connected = server.status.kind === 'connected'
  const emojiAllowed = tools.some((item) => item.tool === 'emoji')
  // Manage emoji was lost while the page was open: back to the list, for good.
  if (page === 'emoji' && !emojiAllowed) setPage(null)
  const nested = page === 'emoji' && emojiAllowed
  useLayoutEffect(() => {
    // Back returns to the Emoji row; losing the page moves focus to the heading.
    if (wasNested.current && !nested) (returning.current ? emojiRow : heading).current?.focus()
    returning.current = false
    wasNested.current = nested
  }, [nested])
  if (nested)
    return (
      <EmojiAdmin
        server={server}
        view={view}
        back={() => {
          returning.current = true
          setPage(null)
        }}
      />
    )
  return (
    <>
      <h2 ref={heading} tabIndex={-1}>
        {sections.admin}
      </h2>
      <section className="settings-page admin-settings">
        <h3>{serverName(server)}</h3>
        <p>
          {connected
            ? 'Manage this server with your current permissions.'
            : 'Reconnect to manage this server.'}
        </p>
        <div className="admin-destinations">
          {tools.map(({ tool, label, description }) => (
            <button
              key={tool}
              ref={tool === 'emoji' ? emojiRow : undefined}
              disabled={!connected}
              onClick={() => (tool === 'emoji' ? setPage('emoji') : setTool(tool))}
              aria-labelledby={`admin-${tool}-label`}
              aria-describedby={`admin-${tool}-description`}
            >
              <span>
                <strong id={`admin-${tool}-label`}>{label}</strong>
                <small id={`admin-${tool}-description`}>{description}</small>
              </span>
              <ChevronRight size={17} aria-hidden="true" />
            </button>
          ))}
        </div>
      </section>
      <AdminDialog tool={tool} summary={server} view={view} close={() => setTool(null)} />
    </>
  )
}
