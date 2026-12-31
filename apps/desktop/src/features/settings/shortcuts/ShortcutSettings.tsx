import { useEffect, useRef, useState } from 'react'
import { openSettings } from '../navigation'
import { ResetNotice } from '../ResetNotice'
import { acceptReset } from '../settingsReset'
import {
  cancelShortcutCapture,
  captureShortcut,
  configureSystemShortcuts,
  saveShortcuts,
  conflicts,
  conflictWith,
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
type Action = (typeof actions)[number]
function message(e: unknown) {
  return e && typeof e === 'object' && 'message' in e ? String(e.message) : String(e)
}
export function ShortcutSettings({ close }: { close: () => void }) {
  const current = useShortcuts((s) => s.snapshot)
  const [draft, setDraft] = useState<Preferences>(empty)
  const [labels, setLabels] = useState(['Not bound', 'Not bound', 'Not bound'])
  const [busy, setBusy] = useState(false)
  const [capturing, setCapturing] = useState<Action['key']>()
  // The action whose shortcut was set last. A clash between mute and deafen shows there.
  const [edited, setEdited] = useState<Action['key']>('deafen')
  const [captureError, setCaptureError] = useState('')
  const cancelled = useRef(false)
  const prompt = useRef<HTMLParagraphElement>(null)
  // Setting or clearing a shortcut replaces the button that was pressed.
  const refocus = useRef<Action['key']>(undefined)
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
  useEffect(() => {
    if (capturing) prompt.current?.focus()
  }, [capturing])
  useEffect(() => {
    if (busy || !refocus.current) return
    // Leave the focus alone if the person has moved on.
    if (!document.activeElement || document.activeElement === document.body)
      document.getElementById(`shortcut-set-${refocus.current}`)?.focus()
    refocus.current = undefined
  })
  async function capture({ key, index }: Action) {
    cancelled.current = false
    setBusy(true)
    setCapturing(key)
    setEdited(key)
    setCaptureError('')
    setError('')
    setSaved(false)
    try {
      const result = await captureShortcut()
      setDraft((d) => ({ ...d, [key]: result.binding }))
      setLabels((l) => l.map((v, i) => (i === index ? result.label : v)))
    } catch (e) {
      if (!cancelled.current) setCaptureError(message(e))
    } finally {
      refocus.current = key
      setBusy(false)
      setCapturing(undefined)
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
  function cancelCapture() {
    cancelled.current = true
    void cancelShortcutCapture().catch((e) => setCaptureError(message(e)))
  }
  function problem({ key, index }: Action) {
    if (key === edited && captureError) return captureError
    const clash = conflictWith(draft, key)
    // Mute and deafen clash with each other: say it once.
    if (!clash || ((clash.name === 'mute' || clash.name === 'deafen') && key !== edited)) return
    return clash.same
      ? `${labels[index]} is already used for ${clash.name}. Choose another shortcut.`
      : `${labels[index]} would also trigger ${clash.name}. Choose a different key or button.`
  }
  function note({ key }: Action) {
    if (key === 'deafen') return 'Also turns off your microphone.'
    if (muteSharesDeafen(draft)) return 'Same shortcut as deafen, so it turns off sound too.'
  }
  const locked = busy || !current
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
        <fieldset className="shortcut-bindings">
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
            <button
              disabled={locked}
              onClick={() => openSettings('audio', { audioFocus: 'binding' })}
            >
              Open Audio
            </button>
          </div>
          {current?.systemBinding ? (
            <>
              <label>
                <input
                  type="checkbox"
                  disabled={locked}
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
            actions.map((action) => {
              const { key, title, index } = action
              const name = title.toLowerCase()
              const about = note(action)
              const wrong = problem(action)
              const described = [about && `shortcut-note-${key}`, wrong && `shortcut-error-${key}`]
              return (
                <div className="shortcut-row" key={key}>
                  <div>
                    <strong>{title}</strong>
                    {capturing === key ? (
                      <p ref={prompt} role="status" tabIndex={-1}>
                        Press and release a key{current?.mouse ? ' or mouse button' : ''} within 15
                        seconds.
                      </p>
                    ) : (
                      about && <p id={`shortcut-note-${key}`}>{about}</p>
                    )}
                  </div>
                  {capturing === key ? (
                    <button aria-label={`Cancel setting ${name}`} onClick={cancelCapture}>
                      Cancel
                    </button>
                  ) : (
                    <div className="shortcut-controls">
                      {draft[key] && (
                        <>
                          <span>{labels[index]}</span>
                          <button
                            disabled={locked}
                            aria-label={`Clear ${name}`}
                            onClick={() => {
                              refocus.current = key
                              setDraft((d) => ({ ...d, [key]: null }))
                              setCaptureError('')
                              setSaved(false)
                            }}
                          >
                            Clear
                          </button>
                        </>
                      )}
                      <button
                        id={`shortcut-set-${key}`}
                        disabled={locked || !current?.captureSupported}
                        aria-label={
                          (draft[key] ? 'Change shortcut for ' : 'Set shortcut for ') + name
                        }
                        aria-describedby={described.filter(Boolean).join(' ') || undefined}
                        onClick={() => void capture(action)}
                      >
                        {draft[key] ? 'Change shortcut' : 'Set shortcut'}
                      </button>
                    </div>
                  )}
                  {wrong && capturing !== key && (
                    <p role="alert" id={`shortcut-error-${key}`} className="form-error">
                      {wrong}
                    </p>
                  )}
                </div>
              )
            })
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
                  disabled={locked}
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
