import { useEffect, useState } from 'react'
import { notificationPreferences, saveNotificationPreferences, testNotification } from './api'
import { useAppStore } from '../../store/app-store'
import { useVoiceStore } from '../voice/store'
import { defaults, notificationLevel, type Preferences, type Level } from './model'

export function NotificationSettings({ close }: { close: () => void }) {
  const [draft, setDraft] = useState<Preferences>(defaults)
  const [loaded, setLoaded] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [status, setStatus] = useState('')
  const server = useAppStore((s) => s.selectedServerId)
  const label = useAppStore((s) => s.servers.find((v) => v.id === server)?.label)
  const view = useVoiceStore((s) => (server ? s.views[server] : undefined))
  useEffect(() => {
    let live = true
    void notificationPreferences()
      .then((p) => {
        if (live) {
          setDraft(p)
          setLoaded(true)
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
  async function save() {
    setBusy(true)
    setError('')
    setStatus('')
    try {
      await saveNotificationPreferences(draft)
      setStatus('Notification settings saved.')
    } catch (e) {
      setError(e && typeof e === 'object' && 'message' in e ? String(e.message) : String(e))
    } finally {
      setBusy(false)
    }
  }
  async function test() {
    setBusy(true)
    setError('')
    try {
      await saveNotificationPreferences(draft)
      await testNotification()
      setStatus(
        'Test sent. If it does not appear, check your operating system notification settings.',
      )
    } catch (e) {
      setError(e && typeof e === 'object' && 'message' in e ? String(e.message) : String(e))
    } finally {
      setBusy(false)
    }
  }
  return (
    <section className="audio-settings notification-settings settings-form">
      <div className="notification-body">
        <p>
          Choose when Sideband gets your attention. Notification previews are private by default.
        </p>
        {error && (
          <p role="alert" className="form-error">
            {error}
          </p>
        )}
        <fieldset disabled={!loaded || busy}>
          <label>
            <input
              type="checkbox"
              checked={draft.dnd}
              onChange={(e) => setDraft({ ...draft, dnd: e.target.checked })}
            />{' '}
            Do not disturb
          </label>
          <p>
            Silence sounds and desktop notifications. Your presence is shown as Do not disturb on
            connected servers.
          </p>
          <label>
            <input
              type="checkbox"
              checked={draft.desktop}
              onChange={(e) => setDraft({ ...draft, desktop: e.target.checked })}
            />{' '}
            Desktop notifications when Sideband is in the background
          </label>
          <label>
            <input
              type="checkbox"
              checked={draft.previews}
              onChange={(e) => setDraft({ ...draft, previews: e.target.checked })}
            />{' '}
            Show message text in desktop notifications
          </label>
          <button
            className="button secondary"
            onClick={() => void test()}
            disabled={!draft.desktop || draft.dnd}
          >
            Save and send test notification
          </button>
          <p>
            Operating system settings can block notifications. Sound volume and output follow Audio
            settings, even when you’re outside voice.
          </p>
          {server && (
            <>
              <h3>{label ?? 'Selected server'}</h3>
              <label>
                <input
                  type="checkbox"
                  checked={draft.mutedServers.includes(server)}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      mutedServers: e.target.checked
                        ? [...draft.mutedServers, server]
                        : draft.mutedServers.filter((id) => id !== server),
                    })
                  }
                />{' '}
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
                      setDraft({
                        ...draft,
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
        <p role="status">{status}</p>
      </div>
      <footer>
        <button className="button secondary" onClick={close}>
          Close
        </button>
        <button className="button primary" disabled={!loaded || busy} onClick={() => void save()}>
          {busy ? 'Saving…' : 'Save settings'}
        </button>
      </footer>
    </section>
  )
}
