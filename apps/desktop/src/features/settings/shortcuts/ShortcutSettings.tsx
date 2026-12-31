import { useEffect, useState } from 'react'
import { openSettings } from '../navigation'
import { ResetNotice } from '../ResetNotice'
import { acceptReset } from '../settingsReset'
import {
  cancelShortcutCapture,
  captureShortcut,
  configureSystemShortcuts,
  saveShortcuts,
  conflicts,
  empty,
  muteSharesDeafen,
  refreshShortcuts,
  useShortcuts,
  type Preferences,
} from './store'
const actions = [
  { key: 'mute', title: 'Toggle mute', index: 1 },
  { key: 'deafen', title: 'Toggle deafen', index: 2 },
] as const
function message(e: unknown) {
  return e && typeof e === 'object' && 'message' in e ? String(e.message) : String(e)
}
export function ShortcutSettings({ close }: { close: () => void }) {
  const current = useShortcuts((s) => s.snapshot)
  const [draft, setDraft] = useState<Preferences>(empty)
  const [labels, setLabels] = useState(['Not bound', 'Not bound', 'Not bound'])
  const [busy, setBusy] = useState(false)
  const [capturing, setCapturing] = useState(false)
  const [error, setError] = useState('')
  const [saved, setSaved] = useState(false)
  useEffect(() => {
    let live = true
    void refreshShortcuts()
      .then((s) => {
        if (live) {
          setDraft(s.preferences)
          setLabels(s.labels)
        }
      })
      .catch((e) => {
        if (live) setError(message(e))
      })
    const timer = setInterval(() => void refreshShortcuts().catch(() => {}), 1000)
    return () => {
      live = false
      clearInterval(timer)
      void cancelShortcutCapture().catch(() => {})
    }
  }, [])
  async function capture({ key, index }: (typeof actions)[number]) {
    setBusy(true)
    setCapturing(true)
    setError('')
    setSaved(false)
    try {
      const result = await captureShortcut()
      setDraft((d) => ({ ...d, [key]: result.binding }))
      setLabels((l) => l.map((v, i) => (i === index ? result.label : v)))
    } catch (e) {
      setError(message(e))
    } finally {
      setBusy(false)
      setCapturing(false)
      void refreshShortcuts().catch(() => {})
    }
  }
  async function apply(preferences: Preferences = draft) {
    setBusy(true)
    setError('')
    setSaved(false)
    try {
      const snapshot = await saveShortcuts(preferences)
      setDraft(snapshot.preferences)
      setLabels(snapshot.labels)
      setSaved(true)
      if (preferences === draft) acceptReset('shortcuts')
    } catch (e) {
      setError(message(e))
    } finally {
      setBusy(false)
    }
  }
  const configured = current?.preferences.ptt || current?.preferences.portal
  const listening =
    current?.suspended || current?.capturing
      ? 'Paused'
      : current?.running
        ? 'Listening'
        : 'Not listening'
  const changed = current && JSON.stringify(current.preferences) !== JSON.stringify(draft)
  return (
    <section className="audio-settings shortcut-settings settings-form">
      <div className="audio-body">
        <ResetNotice page="shortcuts" />
        {error && (
          <p role="alert" className="form-error">
            {error}
          </p>
        )}
        {current?.error && (
          <p role="alert" className="form-error">
            {current.error}
          </p>
        )}
        {saved && (
          <p role="status">
            Saved.{' '}
            {current?.suspended
              ? 'Listening is suspended.'
              : current?.running
                ? 'Global shortcuts are listening.'
                : current?.preferences.ptt ||
                    current?.preferences.mute ||
                    current?.preferences.deafen ||
                    current?.preferences.portal
                  ? 'Listening stopped. Check the platform notice below.'
                  : 'No global shortcuts configured.'}
          </p>
        )}
        <fieldset className="shortcut-bindings" disabled={busy || !current}>
          <legend className="sr-only">Bindings</legend>
          <div className="shortcut-row">
            <div>
              <strong>Push-to-talk</strong>
              <p>
                {configured
                  ? (current.systemBinding ? 'System shortcut' : current.labels[0]) +
                    ' · ' +
                    listening
                  : 'Set up once in Audio.'}
              </p>
            </div>
            <button onClick={() => openSettings('audio', { audioFocus: 'binding' })}>
              Open Audio
            </button>
          </div>
          {current?.systemBinding ? (
            <>
              <label>
                <input
                  type="checkbox"
                  checked={draft.portal}
                  onChange={(e) => {
                    setDraft((d) => ({
                      ...d,
                      portal: e.target.checked,
                      ptt: null,
                      mute: null,
                      deafen: null,
                    }))
                    setSaved(false)
                  }}
                />
                Enable system-managed PTT, mute and deafen
              </label>
              <p>
                Your compositor chooses the keys. Mouse capture is unavailable. Apply to register
                the actions, then configure them in system settings. Deafen also turns off your
                microphone.
              </p>
            </>
          ) : (
            actions.map((action) => (
              <div className="shortcut-row" key={action.key}>
                <div>
                  <strong>{action.title}</strong>
                  {action.key === 'deafen' && <p>Also turns off your microphone.</p>}
                  {action.key === 'mute' && muteSharesDeafen(draft) && (
                    <p>Same shortcut as deafen, so it turns off sound too.</p>
                  )}
                </div>
                {draft[action.key] && (
                  <>
                    <span>{labels[action.index]}</span>
                    <button
                      aria-label={`Clear ${action.title.toLowerCase()}`}
                      onClick={() => {
                        setDraft((d) => ({ ...d, [action.key]: null }))
                        setSaved(false)
                      }}
                    >
                      Clear
                    </button>
                  </>
                )}
                <button
                  disabled={!current?.captureSupported}
                  aria-label={
                    (draft[action.key] ? 'Change shortcut for ' : 'Set shortcut for ') +
                    action.title.toLowerCase()
                  }
                  onClick={(e) => {
                    e.currentTarget.focus()
                    void capture(action)
                  }}
                >
                  {draft[action.key] ? 'Change shortcut' : 'Set shortcut'}
                </button>
              </div>
            ))
          )}
          <p>
            Shortcuts work outside Sideband when your system allows it. Setting one may require
            input permission.
          </p>
          {current?.linux && (
            <>
              <label>
                <input
                  type="checkbox"
                  checked={draft.allowEvdev}
                  onChange={(e) => {
                    setDraft((d) => ({ ...d, allowEvdev: e.target.checked }))
                    setSaved(false)
                  }}
                />
                Allow evdev fallback when the Wayland portal is unavailable
              </label>
              <p>
                evdev can read all keys in every application and requires access to Linux input
                devices. This app does not change system permissions. Apply to select this backend,
                then refresh capabilities.
              </p>
            </>
          )}
        </fieldset>
        {capturing && (
          <div role="status">
            <p>
              Press and release a key{current?.mouse ? ' or mouse button' : ''}. Global actions are
              suspended during capture. Capture times out after 15 seconds.
            </p>
            <button onClick={() => void cancelShortcutCapture().catch((e) => setError(message(e)))}>
              Cancel capture
            </button>
          </div>
        )}
        {conflicts(draft) && (
          <p role="alert">
            Two shortcuts share a trigger and could fire together. Choose different keys or mouse
            buttons.
          </p>
        )}
        <fieldset>
          <legend>Platform status</legend>
          <p>
            {current?.capturing
              ? 'Capturing'
              : current?.suspended
                ? 'Suspended for private input'
                : current?.running
                  ? 'Listening'
                  : 'Not listening'}
          </p>
          {current?.permission && (
            <p>
              Requires {current.permission}. Grant permission only if you want global input
              monitoring.
            </p>
          )}
          {current?.limitations.map((line, i) => (
            <p key={i}>{line}</p>
          ))}
          {(current?.permission === 'Input Monitoring' || current?.systemBinding) && (
            <button
              disabled={busy}
              onClick={() => void configureSystemShortcuts().catch((e) => setError(message(e)))}
            >
              Open system shortcut permissions/settings
            </button>
          )}
          <button disabled={busy} onClick={() => void apply(current?.preferences)}>
            Retry saved bindings
          </button>
        </fieldset>
        <fieldset>
          <legend>Recent input events · local only</legend>
          <p>
            Only shortcut actions and listener state are shown. No typed text, telemetry, or disk
            log.
          </p>
          <ol>
            {current?.events.map((event, i) => (
              <li key={i}>{event}</li>
            ))}
          </ol>
          {!current?.events.length && <p>No events yet.</p>}
        </fieldset>
      </div>
      <footer>
        <button className="button secondary" disabled={busy} onClick={close}>
          Cancel
        </button>
        <button
          className="button primary"
          disabled={busy || !changed || conflicts(draft)}
          onClick={() => void apply()}
        >
          Apply
        </button>
      </footer>
    </section>
  )
}
