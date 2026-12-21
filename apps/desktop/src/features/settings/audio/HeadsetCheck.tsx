import { ChevronDown, Mic, X } from 'lucide-react'
import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { useTalkBinding } from '../../voice/microphone'
import { useVoiceStore } from '../../voice/store'
import { DeviceSelect } from './DeviceSelect'
import { openSettings } from '../navigation'
import {
  deviceMissing,
  type DeviceKind,
  audioError as message,
  environment,
  onAudioLevel,
  save,
  type AudioEnvironment,
  type AudioPreferences,
} from './store'
import {
  denied,
  disconnected,
  noOutput,
  noSignal,
  signalFloor,
  useHeadsetTest,
} from './useHeadsetTest'
import './headset.css'

type Choices = Pick<AudioPreferences, 'input' | 'output'>

type Props = {
  onClose: () => void
  onComplete: (applied: Choices, env: AudioEnvironment) => void
  devices?: Choices
}

// Refresh only while the panel is open. A USB device may arrive without
// a browser devicechange event, especially before permission is granted.
function useHeadsetDevices() {
  const [env, setEnv] = useState<AudioEnvironment | null>(null)
  const [error, setError] = useState('')
  useEffect(() => {
    let closed = false
    let timer: ReturnType<typeof setTimeout>
    async function refresh() {
      try {
        const next = await environment({ publish: false })
        if (closed) return
        setEnv(next)
        setError('')
      } catch (e) {
        if (closed) return
        setError(message(e))
      }
      timer = setTimeout(() => void refresh(), 3000)
    }
    void refresh()
    return () => {
      closed = true
      clearTimeout(timer)
    }
  }, [])
  return { env, error }
}

function InputLevel({ testing, hint, alert }: { testing: boolean; hint: string; alert: boolean }) {
  const [level, setLevel] = useState(-96)
  const [heard, setHeard] = useState(false)
  useEffect(() => {
    if (!testing) return
    let live = true
    const subscription = onAudioLevel((value) => {
      if (!live) return
      setLevel(value)
      if (value > signalFloor) setHeard(true)
    }).catch(() => () => {})
    return () => {
      live = false
      void subscription.then((off) => off())
    }
  }, [testing])
  const segments = Math.round(((level + 96) * 36) / 96)
  return (
    <>
      <div
        role="meter"
        aria-label="Microphone input level"
        aria-valuemin={-96}
        aria-valuemax={0}
        aria-valuenow={testing ? level : -96}
      >
        <span style={{ width: (testing ? (segments / 36) * 100 : 0) + '%' }} />
      </div>
      <p
        role="status"
        className={alert ? 'headset-error' : testing && heard ? 'headset-signal' : undefined}
      >
        {!testing
          ? hint
          : heard
            ? 'Input detected. Speak to check the level. The test stops in 10 seconds.'
            : noSignal}
      </p>
    </>
  )
}

function Readiness({
  vad,
  disabled,
  setup,
}: {
  vad: boolean
  disabled: boolean
  setup: () => void
}) {
  const binding = useTalkBinding()
  function hint() {
    if (vad) return 'When you join voice, speaking will open your microphone.'
    switch (binding.kind) {
      case 'global':
        return 'Listening · Hold ' + binding.label + ' to speak.'
      case 'loading':
        return 'Checking push-to-talk shortcuts…'
      case 'paused':
        return 'Your global shortcut is paused.'
      case 'unavailable':
        return 'Your global shortcut is unavailable. Your microphone is off.'
      case 'review':
        return 'Review your previous key before using it outside Sideband.'
      case 'missing':
        return 'Mic off until you set up a global key.'
    }
  }
  return (
    <section className="headset-readiness" aria-label="Microphone mode">
      <div>
        <strong>
          <Mic size={18} aria-hidden="true" />
          {vad ? 'Voice activation' : 'Push-to-talk'}
        </strong>
        <p aria-live="polite">{hint()}</p>
      </div>
      {!vad && (
        <button
          className="button secondary"
          disabled={disabled || binding.kind === 'loading'}
          onClick={setup}
        >
          {binding.kind === 'missing' ? 'Set up key' : 'Open Audio'}
        </button>
      )}
    </section>
  )
}

export function HeadsetCheck({ onClose, onComplete, devices }: Props) {
  const id = useId()
  const dialog = useRef<HTMLDialogElement>(null)
  const output = useRef<HTMLSelectElement>(null)
  const input = useRef<HTMLSelectElement>(null)
  const active = useVoiceStore((s) => s.active)
  const { env, error: loadError } = useHeadsetDevices()
  const [edits, setEdits] = useState<Partial<Choices>>(devices ?? {})
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const { testing, start, stop, feedback, clear } = useHeadsetTest()
  const draft = env && { ...env.preferences, ...edits }
  const ready = !!env
  const missingOutput = !!env && !!draft && deviceMissing(env, 'output', draft.output)
  const missingInput = !!env && !!draft && deviceMissing(env, 'input', draft.input)
  const changed =
    !!env &&
    !!draft &&
    (draft.input !== env.preferences.input || draft.output !== env.preferences.output)

  useLayoutEffect(() => {
    const element = dialog.current!
    const trigger = document.activeElement
    element.showModal()
    return () => {
      element.close()
      if (trigger instanceof HTMLElement) trigger.focus({ preventScroll: true })
    }
  }, [])
  useLayoutEffect(() => {
    if (ready) (output.current?.disabled ? input : output).current?.focus()
  }, [ready])
  useEffect(() => {
    if (active) onClose()
  }, [active, onClose])
  useEffect(() => {
    if ((testing === 'input' && missingInput) || (testing === 'output' && missingOutput)) {
      void stop()?.catch((e) => setError(message(e)))
    }
  }, [testing, missingInput, missingOutput, stop])

  function stopTesting() {
    void stop()?.catch((e) => setError(message(e)))
  }

  function change(kind: DeviceKind, value: string | null) {
    stopTesting()
    setEdits({ ...edits, [kind]: value })
    setError('')
    clear()
  }

  async function finish() {
    if (!draft || !env || saving || active) return
    setSaving(true)
    try {
      await stop()
      if (useVoiceStore.getState().active) return
      if (changed) await save(draft)
      const { input, output } = draft
      onComplete({ input, output }, { ...env, preferences: draft })
    } catch (e) {
      setError(message(e))
      setSaving(false)
    }
  }

  function device(kind: DeviceKind) {
    if (!env || !draft) return null
    const mic = kind === 'input'
    const missing = mic ? missingInput : missingOutput
    const running = mic && testing === 'input'
    const issue = feedback[kind]
    const unavailable =
      missing &&
      (mic
        ? env.devices.length
          ? disconnected
          : 'Connect a headset, then choose its microphone and output.'
        : noOutput)
    const permission = mic && env.microphone === 'Denied' && !running
    const alert = !!(unavailable || permission || issue?.alert)
    const hint =
      unavailable ||
      (permission && denied) ||
      issue?.text ||
      (mic
        ? 'Microphone off. Start the test to see your input level.'
        : 'Listen for a short sound in the selected device.')
    return (
      <div className="headset-device">
        <label>
          {mic ? 'Microphone' : 'Output device'}
          <span>
            <DeviceSelect
              kind={kind}
              env={env}
              value={draft[kind]}
              selectRef={mic ? input : output}
              disabled={draft.apple || saving}
              onChange={(value) => change(kind, value)}
            />
            <ChevronDown size={20} aria-hidden="true" />
          </span>
        </label>
        <button
          className="button secondary"
          disabled={!!active || saving || (!running && (missing || !!testing))}
          onClick={() => {
            setError('')
            if (running) stopTesting()
            else void start(kind, draft)
          }}
        >
          {running ? 'Stop test' : mic ? 'Test microphone' : 'Play test sound'}
        </button>
        {mic ? (
          <InputLevel key={String(running)} testing={running} hint={hint} alert={alert} />
        ) : (
          <p role="status" className={alert ? 'headset-error' : undefined}>
            {hint}
          </p>
        )}
      </div>
    )
  }

  return createPortal(
    <dialog
      ref={dialog}
      aria-labelledby={id}
      className="headset-check"
      onCancel={(e) => {
        e.preventDefault()
        e.stopPropagation()
        if (!saving) onClose()
      }}
    >
      <header>
        <h2 id={id}>Check your headset</h2>
        <button type="button" aria-label="Close headset check" disabled={saving} onClick={onClose}>
          <X size={20} />
        </button>
        <p>Only on this device. Nothing is recorded or sent to the room.</p>
      </header>
      {env && draft ? (
        <>
          {device('output')}
          {device('input')}
          <Readiness
            vad={draft.mode === 'vad'}
            disabled={saving}
            setup={() => {
              stopTesting()
              onClose()
              openSettings('audio', {
                audioFocus: 'binding',
                audioDevices: changed ? { input: draft.input, output: draft.output } : undefined,
              })
            }}
          />
        </>
      ) : (
        !loadError && <p role="status">Loading audio devices…</p>
      )}
      {(loadError || error) && (
        <p role="alert" className="headset-error">
          {loadError || error}
        </p>
      )}
      <footer>
        <button className="button secondary" disabled={saving} onClick={onClose}>
          Cancel
        </button>
        <button
          className="button primary"
          disabled={
            !ready ||
            saving ||
            !!active ||
            (changed && (!!(draft?.input && missingInput) || !!(draft?.output && missingOutput)))
          }
          onClick={() => void finish()}
        >
          {changed ? 'Apply' : 'Done'}
        </button>
      </footer>
    </dialog>,
    document.body,
  )
}
