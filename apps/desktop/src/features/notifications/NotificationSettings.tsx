import { SettingsLeaveGuard } from '../settings/SettingsLeaveGuard'
import { receiveRoomMessage } from '../channels/roomMessages'
import { useEffect, useState } from 'react'
import { notificationPreferences, saveNotificationPreferences, testNotification } from './api'
import { useAppStore } from '../../store/app-store'
import { useVoiceStore } from '../voice/store'
import { defaults, notificationLevel, type Preferences, type Level } from './model'
import { SoundSettings } from './SoundSettings'
import './notifications.css'

const options = [
  ['dnd', 'Do not disturb', 'Silence sounds and desktop notifications.'],
  ['desktop', 'Desktop notifications', 'Show alerts on this computer.'],
  ['previews', 'Show message text', 'Include a message preview in desktop alerts.'],
] as const

export function NotificationSettings({ close }: { close: () => void }) {
  const [draft, setDraft] = useState<Preferences>(defaults)
  const [saved, setSaved] = useState<Preferences>()
  const dirty = !!saved && JSON.stringify(saved) !== JSON.stringify(draft)
  const [volumeOff, setVolumeOff] = useState(false)
  const loaded = saved !== undefined
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [status, setStatus] = useState('')
  const server = useAppStore((s) => s.selectedServerId)
  const label = useAppStore((s) => s.servers.find((v) => v.id === server)?.label)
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
          />
          {server && (
            <>
              <h3>{label ?? 'Selected server'}</h3>
              <label className="notification-mute">
                <input
                  type="checkbox"
                  checked={draft.mutedServers.includes(server)}
                  onChange={(e) =>
                    edit({
                      mutedServers: e.target.checked
                        ? [...draft.mutedServers, server]
                        : draft.mutedServers.filter((id) => id !== server),
                    })
                  }
                />
                Mute this server
              </label>
              <p>
                Channels default to mentions; direct conversations notify for incoming messages. Do
                not disturb and server mute override every channel.
              </p>
              {[
                ...(view?.channels.filter((c) => c.kind === 2 || c.roomChat) ?? []),
                ...(view?.directMessages ?? []),
              ].map((c) => (
                <label className="notification-channel" key={c.id}>
                  <span>
                    {c.kind === 2 ? '#' : c.kind === 3 ? 'Voice · ' : ''}
                    {c.name}
                    <small>Effective: {notificationLevel(draft, server, c.id)}</small>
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
      {(dirty || busy) && (
        <SettingsLeaveGuard kind="notifications" locked={busy} onReturn={() => {}} />
      )}
    </section>
  )
}
