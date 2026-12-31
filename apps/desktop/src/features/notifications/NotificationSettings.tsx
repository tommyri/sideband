import { SettingsLeaveGuard } from '../settings/SettingsLeaveGuard'
import { receiveRoomMessage } from '../channels/roomMessages'
import { useEffect, useRef, useState } from 'react'
import { notificationPreferences, saveNotificationPreferences, testNotification } from './api'
import { serversChanged, useAppStore } from '../../store/app-store'
import { useVoiceStore } from '../voice/store'
import { defaults, type Preferences, type Level } from './model'
import { serverName } from '../../lib/serverName'
import { FollowedTopics } from '../topics/FollowedTopics'
import { SoundSettings } from './SoundSettings'
import { SoundPackMaker } from './maker/SoundPackMaker'
import './notifications.css'

const options = [
  ['dnd', 'Do not disturb', 'Silence sounds and desktop notifications.'],
  ['desktop', 'Desktop notifications', 'Show alerts on this computer.'],
  ['previews', 'Show message text', 'Include a message preview in desktop alerts.'],
] as const

export function NotificationSettings({
  close,
  atServer = false,
  onTask,
}: {
  close: () => void
  /** Start at the current server instead of the top. */
  atServer?: boolean
  /** The title of what fills the page for now, instead of the page's own. */
  onTask?: (title?: string) => void
}) {
  const heading = useRef<HTMLHeadingElement>(null)
  const [draft, setDraft] = useState<Preferences>(defaults)
  const [saved, setSaved] = useState<Preferences>()
  const dirty = !!saved && JSON.stringify(saved) !== JSON.stringify(draft)
  const [volumeOff, setVolumeOff] = useState(false)
  const loaded = saved !== undefined
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [status, setStatus] = useState('')
  const server = useAppStore((s) => s.selectedServerId)
  const summary = useAppStore((s) => s.servers.find((v) => v.id === server))
  const label = summary ? serverName(summary) : 'Selected server'
  const view = useVoiceStore((s) => (server ? s.views[server] : undefined))
  useEffect(() => {
    let live = true
    void notificationPreferences()
      .then(({ preferences, volumeOff }) => {
        if (live) {
          setDraft(preferences)
          setSaved(preferences)
          setVolumeOff(volumeOff)
        }
      })
      .catch((e) => {
        if (live)
          setError(e && typeof e === 'object' && 'message' in e ? String(e.message) : String(e))
      })
    return () => {
      live = false
    }
  }, [])
  useEffect(() => {
    if (!loaded || !atServer) return
    heading.current?.scrollIntoView({ block: 'start' })
    heading.current?.focus({ preventScroll: true })
  }, [loaded, atServer])
  /** The pack being made: null for a new one, or the id of the one that is changed. */
  const [making, setMaking] = useState<string | null>()
  /** Where focus goes when the maker closes. */
  const opener = useRef('')
  useEffect(() => {
    if (making !== undefined || !opener.current) return
    // The list of packs is read again first.
    const timer = setInterval(() => {
      const target =
        document.getElementById(opener.current) ??
        (opener.current === 'make-sound-pack' ? null : document.getElementById('make-sound-pack'))
      if (!target) return
      target.focus()
      opener.current = ''
      clearInterval(timer)
    }, 50)
    return () => clearInterval(timer)
  }, [making])
  useEffect(() => () => onTask?.(), [onTask])
  function make(pack?: string) {
    opener.current = pack ? 'change-' + pack : 'make-sound-pack'
    setMaking(pack ?? null)
    onTask?.(pack ? 'Change a sound pack' : 'Make a sound pack')
  }
  function closeMaker() {
    setMaking(undefined)
    onTask?.()
  }
  function edit(patch: Partial<Preferences>) {
    setStatus('')
    setDraft({ ...draft, ...patch })
  }

  async function save(test = false) {
    setBusy(true)
    setError('')
    setStatus('')
    try {
      await saveNotificationPreferences(draft)
      receiveRoomMessage(null)
      setSaved(draft)
      // Muting changes what the server icons show.
      serversChanged()
      if (test) await testNotification()
      setStatus(
        test
          ? 'Test sent. If it does not appear, check your operating system notification settings.'
          : 'Changes saved',
      )
    } catch (e) {
      setError(e && typeof e === 'object' && 'message' in e ? String(e.message) : String(e))
    } finally {
      setBusy(false)
    }
  }
  const guard = (dirty || busy) && (
    <SettingsLeaveGuard kind="notifications" locked={busy} onReturn={() => {}} />
  )
  if (making !== undefined)
    return (
      <>
        <SoundPackMaker
          pack={making}
          onClose={closeMaker}
          onSaved={(pack) => {
            // Already saved by the shell. Other changes here still wait.
            const use = (p: Preferences) => ({ ...p, soundPack: pack.id })
            setDraft(use)
            setSaved((p) => p && use(p))
            void notificationPreferences().catch(() => {})
            closeMaker()
            setError('')
            setStatus(`${pack.name} is saved and in use.`)
          }}
        />
        {guard}
      </>
    )
  return (
    <section className="notification-settings settings-form">
      <div className="notification-body">
        <fieldset disabled={!loaded || busy}>
          {options.map(([key, title, detail]) => (
            <label key={key} className="notification-option">
              <span>
                {title}
                <small>{detail}</small>
              </span>
              <input
                type="checkbox"
                role="switch"
                className="settings-switch"
                aria-label={title}
                checked={draft[key]}
                onChange={(e) => edit({ [key]: e.target.checked })}
              />
            </label>
          ))}
          <label className="notification-option">
            <span>
              Room message previews
              <small>Hidden while you share a screen or window.</small>
            </span>
            <input
              type="checkbox"
              role="switch"
              className="settings-switch"
              aria-label="Room message previews"
              checked={!draft.hideRoomPreviews}
              onChange={(event) => edit({ hideRoomPreviews: !event.target.checked })}
            />
          </label>
          <button
            className="button secondary notification-test"
            onClick={() => void save(true)}
            disabled={!draft.desktop || draft.dnd}
          >
            Save and send test notification
          </button>
          <p>Your system can block desktop notifications.</p>
          <SoundSettings
            disabled={draft.disabledSounds}
            dnd={draft.dnd || !!saved?.dnd}
            volumeOff={volumeOff}
            onChange={(disabledSounds) => edit({ disabledSounds })}
            pack={draft.soundPack}
            onPack={(soundPack) => {
              // The file window can have been open for a while.
              setStatus('')
              setDraft((d) => ({ ...d, soundPack }))
            }}
            onMakePack={make}
            onPackRemoved={(id) => {
              const without = (p: Preferences) =>
                p.soundPack === id ? { ...p, soundPack: undefined } : p
              setDraft(without)
              setSaved((p) => p && without(p))
            }}
          />
          {server && (
            <>
              <h3 ref={heading} tabIndex={-1}>
                {label}
              </h3>
              <label className="notification-option notification-mute">
                <span>
                  Mute this server
                  <small>No alerts from {label}, whatever you follow.</small>
                </span>
                <input
                  type="checkbox"
                  role="switch"
                  className="settings-switch"
                  aria-label="Mute this server"
                  checked={draft.mutedServers.includes(server)}
                  onChange={(e) =>
                    edit({
                      mutedServers: e.target.checked
                        ? [...draft.mutedServers, server]
                        : draft.mutedServers.filter((id) => id !== server),
                    })
                  }
                />
              </label>
              {[
                ...(view?.channels.filter((c) => c.kind === 2 || c.roomChat) ?? []),
                ...(view?.directMessages ?? []),
              ].map((c) => (
                <label className="notification-channel" key={c.id}>
                  <span>
                    {c.kind === 2 ? '#' : c.kind === 3 ? 'Voice · ' : ''}
                    {c.name}
                  </span>
                  <select
                    aria-label={`Notifications for ${c.name}`}
                    value={draft.channels[`${server}/${c.id}`] ?? 'mentions'}
                    onChange={(e) =>
                      edit({
                        channels: {
                          ...draft.channels,
                          [`${server}/${c.id}`]: e.target.value as Level,
                        },
                      })
                    }
                  >
                    <option value="all">All messages</option>
                    <option value="mentions">Mentions only</option>
                    <option value="none">None</option>
                  </select>
                </label>
              ))}
              {!view && <p>Connect to this server to configure individual channels.</p>}
            </>
          )}
        </fieldset>
        {server && view && (
          <FollowedTopics
            key={`${server}:${view.ownUserId}`}
            server={server}
            label={label}
            own={view.ownUserId}
            channels={view.channels}
            connected={summary?.status.kind === 'connected'}
          />
        )}
      </div>
      <footer>
        {error ? (
          <p role="alert" className="form-error">
            {error}
          </p>
        ) : (
          <p role="status">{status || (dirty ? 'Unsaved changes' : 'No changes')}</p>
        )}
        <button
          className="button secondary"
          disabled={busy}
          onClick={() => {
            if (!dirty || !saved) return close()
            setDraft(saved)
            setError('')
            setStatus('')
          }}
        >
          Cancel
        </button>
        <button className="button primary" disabled={!dirty || busy} onClick={() => void save()}>
          {busy ? 'Saving…' : 'Save changes'}
        </button>
      </footer>
      {guard}
    </section>
  )
}
