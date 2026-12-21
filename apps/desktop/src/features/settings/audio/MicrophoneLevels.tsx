import {
  createContext,
  useContext,
  useEffect,
  useId,
  useState,
  type CSSProperties,
  type ReactNode,
} from 'react'
import type { useMicrophoneGuidance } from '../../voice/microphone'
import { audioLevel, dbfs, minThresholdDbfs, onAudioLevel, type DeviceKind } from './store'
import { signalFloor } from './useHeadsetTest'

type Levels = { input: number; activation: number | null; heard: boolean }
const quiet: Levels = { input: minThresholdDbfs, activation: null, heard: false }
const LevelsContext = createContext(quiet)

// Share one subscription between Devices and Talking. Only the meters need to
// render on a new sample. Local tests use the selected device's input directly.
export function MicrophoneLevels({
  hidden,
  call,
  testing,
  children,
}: {
  hidden: boolean
  call?: string
  testing: DeviceKind | null
  children: ReactNode
}) {
  const [levels, setLevels] = useState(quiet)
  const local = !call && testing === 'input'
  useEffect(() => {
    let live = true
    let timer: ReturnType<typeof setTimeout>
    async function poll() {
      try {
        const [input, activation] = await audioLevel()
        if (live) setLevels({ input, activation, heard: false })
      } catch {
        if (live) setLevels(quiet)
      }
      if (live) timer = setTimeout(poll, 50)
    }
    if (call && !hidden) void poll()
    const listener = local
      ? onAudioLevel((input) => {
          if (live)
            setLevels((prev) => ({
              input,
              activation: input,
              heard: prev.heard || input > signalFloor,
            }))
        }).catch(() => undefined)
      : undefined
    return () => {
      live = false
      clearTimeout(timer)
      void listener?.then((stop) => stop?.())
      setLevels(quiet)
    }
  }, [call, hidden, local])

  return (
    <LevelsContext value={levels}>
      <div hidden={hidden}>{children}</div>
    </LevelsContext>
  )
}

export function InputMeter({
  testing,
  tip,
  alert,
}: {
  testing: DeviceKind | null
  tip: string
  alert: boolean
}) {
  const { input, heard } = useContext(LevelsContext)
  return (
    <>
      <meter
        className="audio-meter"
        aria-label="Microphone input level"
        min={minThresholdDbfs}
        max={0}
        value={input}
      />
      <p role="status" data-error={alert} data-active={!!testing}>
        {heard && testing === 'input' && !alert ? 'Good level. Only you can see this test.' : tip}
      </p>
    </>
  )
}

export function VoiceSensitivity({
  threshold,
  savedThreshold,
  call,
  testing,
  testButton,
  testError,
  disabled,
  onChange,
}: {
  threshold: number
  savedThreshold: number | null
  call: ReturnType<typeof useMicrophoneGuidance> | null
  testing: boolean
  testButton: { disabled: boolean; onClick: () => void }
  testError: string | null
  disabled: boolean
  onChange: (threshold: number) => void
}) {
  const hint = useId()
  const { activation } = useContext(LevelsContext)
  const listening = call?.label === 'Voice activation'
  const liveCall = listening || call?.transmitting
  const local = !call && testing
  const level = local || (liveCall && savedThreshold !== null) ? activation : null
  const above = level !== null && level > threshold
  const readout = 'Threshold ' + dbfs(threshold)
  // Sensitivity increases to the right, so the meter starts at the quiet end.
  const fill = level === null ? threshold / minThresholdDbfs : 1 - level / minThresholdDbfs
  const status = level === null ? 'Listening' : above ? 'Above threshold' : 'Below threshold'
  return (
    <>
      {savedThreshold === null ? (
        <>
          <div className="audio-activation-detail">
            <strong>Active now · Push-to-talk</strong>
            <p>Apply to transmit when you speak. You can still mute your microphone.</p>
          </div>
          <strong className="audio-mode-compact">
            Push-to-talk is on. Apply to transmit when you speak.
          </strong>
        </>
      ) : (
        <>
          <div className="audio-activation-status">
            {local ? (
              <strong data-active={above}>Mic test · {status}</strong>
            ) : (
              <strong data-active="true">
                Voice activation is on
                {liveCall && threshold !== savedThreshold && ' · Using ' + dbfs(savedThreshold)}
              </strong>
            )}
            {call ? (
              <strong role="status" data-active={call.transmitting}>
                {listening ? 'Listening' : call.label}
              </strong>
            ) : (
              <button {...testButton}>{testing ? 'Stop mic test' : 'Test mic'}</button>
            )}
          </div>
          {call ? (
            <p className={liveCall ? 'audio-activation-detail' : undefined}>{call.guidance}</p>
          ) : (
            <p className={testError ? undefined : 'audio-activation-detail'}>
              {testError || 'Test for 10 seconds on this device. No audio is sent or saved.'}
            </p>
          )}
        </>
      )}
      <div className="audio-sensitivity" data-live={level !== null} data-above={above}>
        <label>
          Sensitivity
          <span>
            {level !== null && <span className="audio-mic-reading">Mic {dbfs(level)}</span>}
            {readout}
          </span>
          <span
            className="audio-sensitivity-track"
            aria-hidden="true"
            style={{ '--fill': fill * 100 + '%' } as CSSProperties}
          />
          <input
            type="range"
            aria-label="Sensitivity"
            aria-valuetext={readout}
            aria-describedby={hint}
            min={0}
            max={-minThresholdDbfs}
            step={1}
            value={-threshold}
            disabled={disabled}
            onChange={(event) => onChange(-event.currentTarget.valueAsNumber)}
          />
          <span>Less sensitive</span>
          <span>More sensitive</span>
        </label>
        <p id={hint}>
          {level === null
            ? 'Move left to ignore more noise or right to pick up quieter speech.'
            : 'The meter moves left as you get louder. The dot marks the threshold.'}
        </p>
      </div>
    </>
  )
}
