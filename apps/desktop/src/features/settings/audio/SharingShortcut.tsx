import { useEffect, useRef, useState } from 'react'
import { bindingLabel } from '../../voice/microphone'
import { voiceShortcut } from '../../voice/shortcuts'
import { message } from '../../stream/api'
import { saveShortcuts, useShortcuts, type Binding, type Preferences } from '../shortcuts/store'

function label(binding: Binding) {
  const m = binding.modifiers
  return [
    m?.ctrl && 'Ctrl',
    m?.alt && 'Alt',
    m?.shift && 'Shift',
    m?.meta && 'Meta',
    bindingLabel(binding.trigger.key ?? ''),
  ]
    .filter(Boolean)
    .join(' + ')
}

function conflict(event: KeyboardEvent, keys: Preferences, ptt: string) {
  const { code } = event
  if (code === ptt || keys.ptt?.trigger.key === code) return 'push-to-talk'
  if (keys.mute?.trigger.key === code) return 'mute'
  if (keys.deafen?.trigger.key === code) return 'deafen'
  if (event.ctrlKey && event.shiftKey && !event.altKey && code === 'KeyD') return 'Diagnostics'
  if (
    voiceShortcut(event) ||
    ((event.metaKey || event.ctrlKey) &&
      event.shiftKey &&
      ['KeyM', 'KeyD', 'ArrowUp', 'ArrowDown'].includes(code))
  )
    return 'another Sideband action'
  return null
}

export function SharingShortcut({ ptt }: { ptt: string }) {
  const snapshot = useShortcuts((s) => s.snapshot)
  const saved = snapshot?.preferences?.sharing
  const [draft, setDraft] = useState<Binding | null | undefined>()
  const current = draft === undefined ? saved : draft
  const [listening, setListening] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [updated, setUpdated] = useState(false)
  const button = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    if (!listening || !snapshot) return
    const key = (e: KeyboardEvent) => {
      e.preventDefault()
      e.stopImmediatePropagation()
      if (e.repeat || e.isComposing || /^(Control|Alt|Shift|Meta)(Left|Right)$/.test(e.code)) return
      if (e.code !== 'Escape') {
        const used = conflict(e, snapshot.preferences, ptt)
        if (used) {
          setError(bindingLabel(e.code) + ' is used for ' + used + '. Try another shortcut.')
          return
        }
        if (!e.code || e.code === 'Unidentified') {
          setError('Try another shortcut.')
          return
        }
        setDraft({
          trigger: { key: e.code },
          modifiers: { ctrl: e.ctrlKey, alt: e.altKey, meta: e.metaKey, shift: e.shiftKey },
        })
      }
      setListening(false)
      setError('')
      requestAnimationFrame(() => button.current?.focus())
    }
    window.addEventListener('keydown', key, true)
    return () => window.removeEventListener('keydown', key, true)
  }, [listening, snapshot, ptt])
  async function save() {
    if (!snapshot || draft === undefined || busy) return
    setBusy(true)
    try {
      const next = await saveShortcuts({ ...snapshot.preferences, sharing: draft })
      useShortcuts.setState({ snapshot: next })
      setDraft(undefined)
      setUpdated(true)
      setError('')
      button.current?.focus()
    } catch (e) {
      setError(message(e))
    } finally {
      setBusy(false)
    }
  }
  const guidance = listening
    ? current
      ? 'Press another shortcut. Escape keeps your previous choice.'
      : 'Press a key combination. Escape cancels.'
    : draft === null
      ? 'Save to remove this shortcut from this device.'
      : !current
        ? 'Optional. Set a shortcut to use while you’re in a game.'
        : snapshot?.systemBinding ||
            (snapshot?.permission && !snapshot.running) ||
            (draft === undefined && !snapshot?.running)
          ? 'Only works in Sideband. Check access in Global shortcuts.'
          : draft
            ? 'After saving, this will also work outside Sideband.'
            : (updated ? 'Saved. ' : '') + 'Works even when a game has focus.'
  return (
    <div className="sharing-shortcut" data-binding-capture={listening}>
      <dl>
        <dt>Pause or resume sharing</dt>
        <dd>{listening ? 'Press keys…' : current ? label(current) : 'Not set'}</dd>
      </dl>
      <p
        role={error ? 'alert' : 'status'}
        data-saved={!!(updated && current && snapshot?.running && !error) || undefined}
      >
        {error || guidance}
      </p>
      <div>
        <button
          type="button"
          ref={button}
          className="button secondary"
          disabled={busy || !snapshot}
          onClick={() => {
            setError('')
            setUpdated(false)
            setListening(!listening)
          }}
        >
          {listening ? 'Cancel' : current ? 'Change shortcut' : 'Set shortcut'}
        </button>
        {!listening && current && (
          <button
            type="button"
            className="button secondary"
            disabled={busy}
            onClick={() => {
              setDraft(saved ? null : undefined)
              setError('')
              setUpdated(false)
            }}
          >
            Clear
          </button>
        )}
        {!listening && draft !== undefined && (
          <button
            type="button"
            className="button primary"
            disabled={busy}
            onClick={() => void save()}
          >
            Save shortcut
          </button>
        )}
      </div>
    </div>
  )
}
