import { useLayoutEffect, type RefObject } from 'react'
import { openSettings } from '../navigation'
import type { usePushToTalk } from './usePushToTalk'

export function PushToTalk({
  ptt,
  button,
  release,
  changeRelease,
  activeMode,
  disabled,
}: {
  ptt: ReturnType<typeof usePushToTalk>
  button: RefObject<HTMLButtonElement | null>
  release: number
  changeRelease: (ms: number) => void
  activeMode: boolean
  disabled: boolean
}) {
  const { pending, previous, snapshot, binding, capturing, system, permission, error } = ptt
  const old = !pending && !capturing ? previous : null
  const label = pending?.label || (system ? 'System shortcut' : snapshot?.labels[0])
  const assigned = snapshot?.preferences.ptt || system || pending
  const captureHint = snapshot?.mouse ? 'Press a key or mouse button' : 'Press a key'
  const needSettings = system || permission || (snapshot && !snapshot.captureSupported)
  const showConfirmation = pending?.legacy && !capturing && !error
  useLayoutEffect(() => {
    if (showConfirmation) button.current?.focus()
  }, [showConfirmation, button])
  function status() {
    if (capturing) return 'Listening for a new shortcut…'
    if (!snapshot) return 'Checking push-to-talk shortcuts…'
    if (permission) return 'Mic off · Input permission needed'
    if (error) return error
    if (pending) return 'Not listening yet · Apply to use ' + label
    if (old) return 'Mic off · Review your previous key'
    if (binding.kind === 'paused') return 'Mic off · Shortcuts paused'
    if (binding.kind === 'global')
      return activeMode
        ? 'Listening · Hold ' + binding.label + ' to speak'
        : 'Apply to use ' + binding.label + ' for push-to-talk'
    if (system) return 'Your system manages this shortcut.'
    if (binding.kind === 'unavailable' || !snapshot.captureSupported)
      return 'Mic off · Shortcut unavailable'
    return 'Mic off · Set up a shortcut to speak'
  }
  function hint() {
    if (capturing) return 'Press Escape to cancel. Other shortcuts are paused.'
    if (permission) return 'Allow ' + snapshot?.permission + ' in system settings, then try again.'
    if (system) return 'Choose your key in system settings.'
    if (old) return old.label + ' could open your mic while typing in other apps.'
    if (binding.kind === 'paused') return 'Listening resumes after you leave the password field.'
    if (snapshot?.error) return snapshot.error
    if (!snapshot) return ''
    if (!snapshot.captureSupported)
      return 'Check access in Global shortcuts or choose Voice activation.'
    return 'This shortcut works outside Sideband, including in games.'
  }
  function action() {
    if (capturing) return 'Cancel capture'
    if (system) return 'Configure'
    if (needSettings) return 'Open settings'
    if (error) return 'Try again'
    if (old) return 'Use ' + old.label
    return assigned ? 'Change key' : 'Set up key'
  }
  function select() {
    if (capturing) ptt.cancelCapture()
    else if (system || permission) ptt.configure()
    else if (needSettings) openSettings('shortcuts')
    else if (old && !error) ptt.confirm()
    else void ptt.capture()
  }
  if (showConfirmation)
    return (
      <div className="audio-confirm">
        <h3>Use {label} outside Sideband?</h3>
        <p>
          While in voice, pressing {label} in another app can open your mic. Apply only if you want
          to use it in games and other apps.
        </p>
        <button ref={button} disabled={disabled} onClick={() => void ptt.capture()}>
          Choose another key
        </button>
      </div>
    )
  return (
    <>
      <p
        className="audio-listener"
        data-active={ptt.active && !pending && !capturing && !error && activeMode}
        role={error || permission ? 'alert' : 'status'}
      >
        {status()}
      </p>
      <div className="audio-key">
        <span data-capturing={capturing}>
          {capturing
            ? captureHint
            : old
              ? 'In-app key · ' + old.label
              : assigned
                ? label
                : 'No shortcut'}
        </span>
        <button ref={button} disabled={disabled || !snapshot} onClick={select}>
          {action()}
        </button>
      </div>
      <p>{hint()}</p>
      {old && !needSettings ? (
        <button className="audio-another" disabled={disabled} onClick={() => void ptt.capture()}>
          Choose another key
        </button>
      ) : (
        <label className="audio-delay">
          Release delay
          <span>
            <input
              aria-label="Release delay"
              aria-describedby="audio-delay-hint"
              type="number"
              min={0}
              max={2000}
              step={10}
              value={Number.isNaN(release) ? '' : release}
              onChange={(e) => changeRelease(e.target.valueAsNumber)}
              disabled={disabled || capturing}
            />{' '}
            ms
          </span>
          <small id="audio-delay-hint">Keep the end of a word after you let go.</small>
        </label>
      )}
    </>
  )
}
