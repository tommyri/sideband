import { useEffect, useRef, useState } from 'react'
import { useTalkBinding } from '../../voice/microphone'
import { openSettings } from '../navigation'
import {
  cancelShortcutCapture,
  captureShortcut,
  configureSystemShortcuts,
  refreshShortcuts,
  useShortcuts,
  type Binding,
  type Preferences,
} from '../shortcuts/store'
import { audioError } from './store'

type Choice = { binding: Binding; label: string; legacy?: boolean }
function conflict(preferences: Preferences, choice: Choice) {
  for (const [key, title] of [
    ['mute', 'Toggle mute'],
    ['deafen', 'Toggle deafen'],
    ['sharing', 'Pause or resume sharing'],
  ] as const) {
    const other = preferences[key]
    if (other && JSON.stringify(other.trigger) === JSON.stringify(choice.binding.trigger))
      return choice.label + ' is already assigned to ' + title + '.'
  }
  return ''
}

export function usePushToTalk() {
  const snapshot = useShortcuts((s) => s.snapshot)
  const binding = useTalkBinding()
  const [pending, setPending] = useState<Choice>()
  const [capturing, setCapturing] = useState(false)
  const request = useRef<object | null>(null)
  const [error, setError] = useState('')
  const conflictMessage = pending && snapshot ? conflict(snapshot.preferences, pending) : ''
  const previous =
    !snapshot?.preferences.ptt && !snapshot?.systemBinding ? snapshot?.legacyPtt : null
  const system = snapshot?.systemBinding
  const permission =
    !!snapshot?.permission &&
    !snapshot.running &&
    (!!snapshot.error || !!error || !!snapshot.preferences.ptt)
  const active = binding.kind === 'global'
  function cancelCapture() {
    if (!request.current) return
    request.current = null
    setCapturing(false)
    void cancelShortcutCapture().catch((e) => setError(audioError(e)))
  }
  useEffect(
    () => () => {
      if (request.current) {
        request.current = null
        void cancelShortcutCapture().catch(() => {})
      }
    },
    [],
  )
  useEffect(() => {
    if (!capturing) return
    const onKey = (event: KeyboardEvent) => {
      event.preventDefault()
      event.stopPropagation()
      if (event.key === 'Escape') cancelCapture()
    }
    window.addEventListener('keydown', onKey, true)
    return () => window.removeEventListener('keydown', onKey, true)
  }, [capturing])
  async function capture() {
    if (request.current) return
    const run = {}
    request.current = run
    setError('')
    setCapturing(true)
    try {
      const result = await captureShortcut()
      if (request.current === run && result.binding.trigger.key !== 'Escape') setPending(result)
    } catch (e) {
      if (request.current === run) setError(audioError(e))
    } finally {
      if (request.current === run) {
        request.current = null
        setCapturing(false)
        void refreshShortcuts().catch(() => {})
      }
    }
  }
  function reset() {
    cancelCapture()
    setPending(undefined)
    setError('')
  }
  return {
    snapshot,
    binding,
    previous,
    active,
    capturing,
    permission,
    system,
    pending,
    valid: pending ? !conflictMessage && !error : active,
    error: error || conflictMessage,
    reset,
    cancelCapture,
    capture,
    confirm: () => {
      if (previous) setPending({ ...previous, legacy: true })
    },
    configure: () => {
      if (system && !snapshot.preferences.portal) openSettings('shortcuts')
      else void configureSystemShortcuts().catch((e) => setError(audioError(e)))
    },
  }
}
