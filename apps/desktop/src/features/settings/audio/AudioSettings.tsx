import { ChevronRight } from 'lucide-react'
import { useAppStore } from '../../../store/app-store'
import { usePushToTalk } from './usePushToTalk'
import { PushToTalk } from './PushToTalk'
import { signalFloor, useHeadsetTest } from './useHeadsetTest'
import { DeviceSelect } from './DeviceSelect'
import { HeadsetCheck } from './HeadsetCheck'
import { dismissHeadsetCheck } from './headsetOffer'
import { useMicrophoneGuidance } from '../../voice/microphone'
import { SharingShortcut } from './SharingShortcut'
import { shortcutLabel } from '../../voice/shortcuts'
import './audio.css'
import { openDiagnostics } from '../../diagnostics/api'
import { openSettings } from '../navigation'
import { SettingsLeaveGuard } from '../SettingsLeaveGuard'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { useVoiceStore, refreshVoice } from '../../voice/store'
import { memberAction } from '../../voice/api'
import {
  acknowledgeVoiceActivation,
  audioError as message,
  audioLevel,
  defaults,
  deviceMissing,
  effectiveInput,
  environment,
  inputCount,
  onAudioLevel,
  save,
  stopAudioTest,
  testAudio,
  useAudioStore,
  type AudioEnvironment,
  type AudioPreferences,
} from './store'

/** Inputs offered when the host does not report a device's count; settings accept up to 64. */
const UNKNOWN_INPUTS = 16
const modeNames: Record<string, string> = {
  ptt: 'Push-to-talk',
  vad: 'Voice activation',
}
function InputChannel({
  env,
  draft,
  change,
}: {
  env: AudioEnvironment
  draft: AudioPreferences
  change: (value: number) => void
}) {
  const count = inputCount(env, draft.input)
  const choice = draft.inputChannel
  const shown = effectiveInput(choice, count)
  return (
    <>
      <label>
        Microphone input
        <select
          aria-label="Microphone input"
          disabled={draft.apple}
          value={shown}
          onChange={(e) => change(Number(e.target.value))}
        >
          {Array.from({ length: count ?? UNKNOWN_INPUTS }, (_, i) => (
            <option key={i + 1} value={i + 1}>
              Input {i + 1}
            </option>
          ))}
          {count === null && choice > UNKNOWN_INPUTS && (
            <option value={choice}>Input {choice}</option>
          )}
          {(count === null || count > 1) && <option value={0}>Average of all inputs</option>}
        </select>
      </label>
      {!draft.apple && shown !== choice && (
        <p className="audio-hint">
          {count === 1
            ? 'This device has one input; it uses Input 1.'
            : `This device has no Input ${choice}; it uses Input 1.`}
        </p>
      )}
    </>
  )
}
function InputMeter({
  testing,
  active,
  tip,
  alert,
}: {
  testing: 'input' | 'output' | null
  active: boolean
  tip: string
  alert: boolean
}) {
  const [heard, setHeard] = useState(false)
  const inputTest = testing === 'input'
  const [level, setLevel] = useState(-96)
  useEffect(() => {
    let live = true
    if (!active && !inputTest) return
    const report = (value: number) => {
      if (!live) return
      setLevel(value)
      if (inputTest && value > signalFloor) setHeard(true)
    }
    const unlisten = inputTest ? onAudioLevel(report).catch(() => () => {}) : undefined
    const timer = active
      ? setInterval(
          () =>
            void audioLevel()
              .then(report)
              .catch(() => {}),
          100,
        )
      : undefined
    return () => {
      live = false
      clearInterval(timer)
      void unlisten?.then((stop) => stop())
    }
  }, [active, inputTest])
  return (
    <>
      <meter
        className="audio-meter"
        aria-label="Microphone input level"
        min={-96}
        max={0}
        value={active || inputTest ? level : -96}
      />
      <p role="status" data-error={alert} data-active={!!testing}>
        {heard && inputTest && !alert ? 'Good level. Only you can see this test.' : tip}
      </p>
    </>
  )
}

export type AudioSettingsFocus = 'microphone' | 'talkingMode' | 'binding'

export function AudioSettings({
  close,
  initialFocus,
  audioDevices,
}: {
  close: () => void
  initialFocus?: AudioSettingsFocus
  audioDevices?: Pick<AudioPreferences, 'input' | 'output'>
}) {
  const microphone = useRef<HTMLSelectElement>(null)
  const keyButton = useRef<HTMLButtonElement>(null)
  const talkingMode = useRef<HTMLButtonElement>(null)
  const talking = useRef<HTMLElement>(null)
  const refreshFocus = useRef<HTMLButtonElement | null>(null)
  const processing = useRef<HTMLDetailsElement>(null)
  const applyButton = useRef<HTMLButtonElement>(null)
  const restoreApplyFocus = useRef(false)
  const advancedButton = useRef<HTMLButtonElement>(null)
  const [advanced, setAdvanced] = useState(false)
  const [atTop, setAtTop] = useState(!initialFocus || initialFocus === 'microphone')
  const [checkingHeadset, setCheckingHeadset] = useState(false)
  const [applying, setApplying] = useState(false)
  const [applyError, setApplyError] = useState('')
  const appleProcessing = useRef<HTMLInputElement>(null)
  const [env, setEnv] = useState<AudioEnvironment | null>(null)
  const [draft, setDraft] = useState<AudioPreferences>(defaults)
  const [error, setError] = useState('')
  const [status, setStatus] = useState('')
  const [busy, setBusy] = useState(false)
  const active = useVoiceStore((s) => s.active)
  const view = useVoiceStore((s) => (active ? s.views[active.serverId] : undefined))
  const stats = useVoiceStore((s) => (active ? s.stats[active.serverId] : undefined))
  const channel = view?.channels.find((c) => c.id === active?.channelId)
  const connection = useAppStore(
    (s) => s.servers.find((s) => s.id === active?.serverId)?.status.kind,
  )
  const mic = useMicrophoneGuidance({
    server: active?.serverId,
    view,
    channel,
    connection,
    surface: 'settings',
  })
  const saved = useAudioStore((s) => s.preferences)

  const ptt = usePushToTalk()
  const { testing, start, stop, feedback, clear } = useHeadsetTest()
  const ready = !!env
  const calibrating = useRef(false)
  const blocked = busy || applying || ptt.capturing
  const modePending = saved.mode !== draft.mode
  const dirty =
    ready &&
    (!!ptt.pending ||
      (Object.keys(defaults) as (keyof AudioPreferences)[]).some(
        (key) => draft[key] !== saved[key],
      ))
  const invalidDelay =
    draft.mode === 'ptt' &&
    !(draft.releaseMs >= 0 && draft.releaseMs <= 2000 && draft.releaseMs % 10 === 0)
  const missingInput = !!env && deviceMissing(env, 'input', draft.input)
  const missingOutput = !!env && deviceMissing(env, 'output', draft.output)
  const denied = env?.microphone === 'Denied'
  const canApply =
    dirty &&
    !blocked &&
    !invalidDelay &&
    draft.jitterMin <= draft.jitterMax &&
    !(missingInput && draft.input) &&
    !(missingOutput && draft.output) &&
    (draft.mode !== 'ptt' || ptt.valid || (!modePending && !ptt.pending && !ptt.error))
  useEffect(() => {
    let live = true
    let timer: ReturnType<typeof setTimeout>
    let first = true
    async function load() {
      try {
        const next = await environment({ publish: first })
        if (!live) return
        setEnv(next)
        if (first) {
          setDraft(next.preferences)
          setError('')
          first = false
        }
      } catch (e) {
        if (!live) return
        if (first) setError(message(e))
      }
      timer = setTimeout(() => void load(), 3000)
    }
    void load()
    return () => {
      live = false
      clearTimeout(timer)
    }
  }, [])
  // The headset dialog can hand off pending devices without remounting Audio.
  const [handoff, setHandoff] = useState<typeof audioDevices>()
  if (ready && handoff !== audioDevices) {
    setHandoff(audioDevices)
    if (audioDevices) setDraft((current) => ({ ...current, ...audioDevices }))
  }
  useEffect(() => {
    if (testing && (active || (testing === 'input' ? missingInput : missingOutput)))
      void stop()?.catch((e) => setError(message(e)))
  }, [active, testing, missingInput, missingOutput, stop])
  useEffect(() => {
    return () => {
      if (calibrating.current) void stopAudioTest().catch(() => {})
    }
  }, [])
  function revealTalking() {
    talking.current?.scrollIntoView?.({ block: 'start' })
    setAtTop(false)
  }
  function goToTalking() {
    talkingMode.current?.focus()
    revealTalking()
  }
  useLayoutEffect(() => {
    if (!initialFocus || !ready) return
    if (initialFocus === 'microphone' && microphone.current?.disabled) {
      if (processing.current) processing.current.open = true
      setAdvanced(true)
    } else if (initialFocus === 'microphone') microphone.current?.focus()
    else {
      const target = initialFocus === 'binding' ? keyButton.current : null
      ;(target ?? talkingMode.current)?.focus()
      talking.current?.scrollIntoView?.({ block: 'start' })
    }
  }, [ready, initialFocus, audioDevices])
  useLayoutEffect(() => {
    if (advanced) {
      const target =
        initialFocus === 'microphone' && microphone.current?.disabled
          ? appleProcessing.current
          : processing.current?.querySelector('summary')
      target?.focus()
      if (target && target !== appleProcessing.current)
        target.closest('.personal-audio-body')?.scrollTo?.(0, 0)
    }
  }, [advanced, initialFocus])
  useLayoutEffect(() => {
    if (applying || !restoreApplyFocus.current) return
    restoreApplyFocus.current = false
    const target = applyError ? applyButton.current : talkingMode.current
    target?.focus()
  }, [applying, applyError])
  useLayoutEffect(() => {
    if (!busy && refreshFocus.current) {
      refreshFocus.current.focus()
      refreshFocus.current = null
    }
  }, [busy])

  function discard() {
    if (testing) void stop()?.catch((e) => setError(message(e)))
    ptt.reset()
    setDraft(saved)
    setError('')
    setApplyError('')
    setStatus('')
    clear()
  }
  async function apply() {
    if (!canApply) return
    restoreApplyFocus.current = !advanced
    setApplying(true)
    setError('')
    setStatus('')
    setApplyError('')
    try {
      await stop()
      await save(draft, ptt.pending?.binding)
      setDraft(useAudioStore.getState().preferences)
      ptt.reset()
      clear()
      setEnv((value) => value && { ...value, openMicrophoneRemoved: false })
      setStatus('Applied and saved.')
    } catch (e) {
      setApplyError(message(e) || 'Audio settings could not be saved.')
    } finally {
      setApplying(false)
    }
  }
  function change<K extends keyof AudioPreferences>(key: K, value: AudioPreferences[K]) {
    setDraft((d) => ({ ...d, [key]: value }))
    setApplyError('')
    setStatus('')
  }
  async function perform(action: () => Promise<unknown>, success = '') {
    setBusy(true)
    setError('')
    setStatus('')
    try {
      await action()
      setStatus(success)
    } catch (e) {
      setError(message(e))
    } finally {
      setBusy(false)
    }
  }
  function slider(key: keyof AudioPreferences, label: string, min: number, max: number, step = 1) {
    return (
      <label className="audio-control">
        {label} <span>{String(draft[key])}</span>
        <input
          aria-label={label}
          type="range"
          min={min}
          max={max}
          step={step}
          value={Number(draft[key])}
          onChange={(e) => change(key, Number(e.target.value))}
        />
      </label>
    )
  }

  const deviceTip = active
    ? 'Leave voice to run a local check.'
    : missingInput || missingOutput
      ? 'Headset disconnected. Choose another device.'
      : testing === 'output'
        ? 'Playing a test sound in your headphones.'
        : testing === 'input'
          ? 'Speak to check the level. Only you can see this test.'
          : feedback.input?.text ||
            feedback.output?.text ||
            (denied
              ? 'Microphone access is off. Allow Sideband in your system’s privacy settings.'
              : 'Tests stay on this computer. Nothing is recorded.')
  return (
    <section className="personal-audio">
      <div
        className="personal-audio-body"
        onScroll={(e) => setAtTop(e.currentTarget.scrollTop === 0)}
      >
        <header>
          <h2 tabIndex={-1}>{advanced ? 'Advanced audio' : 'Audio'}</h2>
          {!active && env && (
            <button
              disabled={blocked || !!testing}
              onClick={(e) => {
                e.currentTarget.focus()
                setCheckingHeadset(true)
              }}
            >
              Check your headset
            </button>
          )}
        </header>
        {!env ? (
          !error && <p role="status">Loading audio devices…</p>
        ) : (
          <>
            <div hidden={advanced}>
              <section className="audio-devices">
                <div className="audio-group-header">
                  <h3>Devices</h3>
                  <button
                    className="audio-scroll"
                    disabled={blocked || !!testing}
                    onClick={goToTalking}
                  >
                    Talking ↓
                  </button>
                </div>
                {(['input', 'output'] as const).map((kind) => {
                  const input = kind === 'input'
                  const running = testing === kind
                  return (
                    <div key={kind}>
                      <div className="audio-device">
                        <label>
                          {input ? 'Microphone' : 'Output device'}
                          <DeviceSelect
                            env={env}
                            kind={kind}
                            selectRef={input ? microphone : undefined}
                            disabled={blocked || draft.apple || !!testing}
                            value={draft[kind]}
                            onChange={(value) => {
                              clear()
                              change(kind, value)
                            }}
                          />
                        </label>
                        <button
                          disabled={
                            blocked ||
                            !!active ||
                            (!!testing && !running) ||
                            (input ? missingInput || denied : missingOutput)
                          }
                          onClick={() => {
                            if (running) void stop()?.catch((e) => setError(message(e)))
                            else {
                              clear()
                              setStatus('')
                              void start(kind, draft)
                            }
                          }}
                        >
                          {running
                            ? input
                              ? 'Stop test'
                              : 'Playing…'
                            : input
                              ? 'Test microphone'
                              : 'Play test sound'}
                        </button>
                      </div>
                      {input && (
                        <InputMeter
                          key={testing}
                          active={!!active}
                          testing={testing}
                          tip={deviceTip}
                          alert={
                            denied ||
                            missingInput ||
                            missingOutput ||
                            !!feedback.input?.alert ||
                            !!feedback.output?.alert
                          }
                        />
                      )}
                    </div>
                  )
                })}
              </section>
              <section className="audio-talking" ref={talking}>
                <div className="audio-group-header">
                  <h3>Talking</h3>
                  {draft.mode === 'ptt' && !ptt.previous && (
                    <button
                      className="audio-scroll"
                      disabled={blocked || !!testing}
                      onClick={() => {
                        const field = talking.current?.querySelector('input')
                        field?.focus()
                        field?.closest('label')?.scrollIntoView?.({ block: 'start' })
                      }}
                    >
                      Release delay ↓
                    </button>
                  )}
                </div>
                <div className="audio-modes" role="group" aria-label="Talking mode">
                  {(['ptt', 'vad'] as const).map((mode) => (
                    <button
                      key={mode}
                      ref={draft.mode === mode ? talkingMode : undefined}
                      aria-pressed={draft.mode === mode}
                      disabled={blocked || !!testing}
                      onClick={() => {
                        if (mode !== draft.mode) {
                          ptt.reset()
                          change('mode', mode)
                          if (invalidDelay) change('releaseMs', saved.releaseMs)
                        }
                        revealTalking()
                      }}
                    >
                      {modeNames[mode]}
                    </button>
                  ))}
                  {atTop &&
                    draft.mode === 'ptt' &&
                    ptt.binding.kind === 'missing' &&
                    !ptt.pending &&
                    !ptt.error &&
                    !ptt.system &&
                    ptt.snapshot?.captureSupported && (
                      <button
                        className="audio-setup-link"
                        aria-label="Set up key in Talking"
                        disabled={blocked || !!testing}
                        onClick={() => {
                          keyButton.current?.focus()
                          revealTalking()
                        }}
                      >
                        Set up key
                      </button>
                    )}
                </div>
                {modePending && <p>Active now · {modeNames[saved.mode]}</p>}
                {draft.mode === 'ptt' ? (
                  <div>
                    <PushToTalk
                      ptt={ptt}
                      activeMode={!modePending}
                      button={keyButton}
                      disabled={busy || applying || !!testing}
                      release={draft.releaseMs}
                      changeRelease={(value) => change('releaseMs', value)}
                    />
                  </div>
                ) : (
                  <div className="audio-activation">
                    <strong>{modePending ? 'Speak to transmit' : 'Voice activation is on'}</strong>
                    <p>
                      {modePending
                        ? 'When you apply, Sideband will send your voice when you speak. You can still mute your microphone.'
                        : mic.guidance}
                    </p>
                    {env.openMicrophoneRemoved && !dirty && (
                      <>
                        <p>Voice activation has replaced Open microphone.</p>
                        <button
                          disabled={blocked}
                          onClick={() =>
                            void perform(async () => {
                              await acknowledgeVoiceActivation()
                              setEnv({ ...env, openMicrophoneRemoved: false })
                              talkingMode.current?.focus()
                            })
                          }
                        >
                          Got it
                        </button>
                      </>
                    )}
                  </div>
                )}
              </section>
            </div>
            <details hidden={!advanced} ref={processing} className="audio-disclosure">
              <summary>
                <ChevronRight size={16} /> Microphone processing
              </summary>
              <fieldset disabled={busy || applying}>
                <legend className="sr-only">Microphone processing</legend>
                {env.apple && (
                  <label>
                    <input
                      ref={appleProcessing}
                      type="checkbox"
                      checked={draft.apple}
                      onChange={(e) => {
                        const enabled = e.currentTarget.checked
                        setApplyError('')
                        setDraft((d) => ({
                          ...d,
                          apple: enabled,
                          input: null,
                          output: null,
                          echo: false,
                          gain: false,
                          noise: 'off',
                        }))
                      }}
                    />
                    Use Apple voice processing
                  </label>
                )}
                <label>
                  <input
                    type="checkbox"
                    disabled={draft.apple || !env.sonora}
                    checked={draft.echo}
                    onChange={(e) => change('echo', e.target.checked)}
                  />
                  Echo cancellation — reduces speaker echo; adds CPU work (1.5 ms/frame budget).
                </label>
                <label>
                  Noise suppression
                  <select
                    aria-label="Noise suppression"
                    disabled={draft.apple}
                    value={draft.noise}
                    onChange={(e) => change('noise', e.target.value)}
                  >
                    <option value="off">Off</option>
                    {env.sonora && (
                      <option value="sonora">WebRTC · about 7 ms added latency</option>
                    )}
                    {env.rnnoise && <option value="rnnoise">RNNoise · 10 ms added latency</option>}
                  </select>
                </label>
                <label>
                  <input
                    type="checkbox"
                    disabled={draft.apple || !env.sonora}
                    checked={draft.gain}
                    onChange={(e) => change('gain', e.target.checked)}
                  />
                  Automatic gain — steadies microphone volume; adds CPU work (1.5 ms/frame budget).
                </label>
                <p>
                  {draft.apple
                    ? 'Apple processing uses system-default devices and includes echo cancellation, noise suppression and automatic gain; software stages are disabled. Device latency varies.'
                    : 'All processing is off by default. Software chain budget: 3 ms per 10 ms frame.'}{' '}
                  {!env.sonora &&
                    !env.rnnoise &&
                    'Software processing models are not included in this build.'}
                </p>
              </fieldset>
              <fieldset disabled={busy || applying}>
                <legend>Device options</legend>
                <InputChannel
                  env={env}
                  draft={draft}
                  change={(value) => change('inputChannel', value)}
                />
                <p className="audio-hint">
                  For interfaces with several inputs: pick the one your microphone is plugged into.
                  Averaging lowers a single microphone’s level and adds the noise of the unused
                  inputs.
                </p>
                <p>
                  Microphone permission: {env.microphone}. If denied, enable Sideband in your
                  system’s microphone privacy settings.
                </p>
                <button
                  onClick={(event) => {
                    refreshFocus.current = event.currentTarget
                    void perform(async () => {
                      const next = await environment()
                      setEnv(next)
                    }, 'Device list refreshed.')
                  }}
                >
                  Refresh devices
                </button>
              </fieldset>
              {draft.mode === 'vad' && (
                <fieldset disabled={busy || applying}>
                  <legend>Talking controls</legend>
                  {slider('threshold', 'Activation threshold (dBFS)', -96, 0)}
                  {slider('hangoverMs', 'Quiet hangover (ms)', 0, 5000, 10)}
                  <button
                    disabled={!!active}
                    onClick={() =>
                      void perform(async () => {
                        calibrating.current = true
                        try {
                          change('threshold', Math.round(await testAudio(draft, 'calibrate')))
                        } finally {
                          calibrating.current = false
                        }
                      }, 'Calibration complete. Apply to save the new threshold.')
                    }
                  >
                    Auto-calibrate · stay quiet for 2 seconds
                  </button>
                  <p>
                    Calibration listens locally to background noise and sets the threshold 12 dB
                    above its median. Leave voice first.
                  </p>
                </fieldset>
              )}
            </details>
            <details hidden={!advanced} className="audio-disclosure">
              <summary>
                <ChevronRight size={16} />
                Network and playback
              </summary>
              <fieldset disabled={busy || applying}>
                <legend>Output</legend>
                {slider('master', 'Master volume (%)', 0, 200)}
                {slider('cues', 'Cue volume (%)', 0, 100)}
                {slider('attenuation', 'Reduce other voices while speaking (%)', 0, 50)}
              </fieldset>
              {active && view && (
                <fieldset disabled={busy || applying}>
                  <legend>People in this server</legend>
                  {view.members
                    .filter((m) => m.id !== view.ownUserId && !m.deleted)
                    .map((m) => (
                      <label key={`${m.id}:${m.volume}`}>
                        @{m.username} · {m.volume}%
                        <input
                          aria-label={`Volume for ${m.username}`}
                          type="range"
                          min="0"
                          max="200"
                          defaultValue={m.volume}
                          onPointerUp={(e) => {
                            const volume = Number(e.currentTarget.value)
                            void perform(async () => {
                              await memberAction({
                                serverId: active.serverId,
                                userId: m.id,
                                action: 'volume',
                                volume,
                                enabled: null,
                                channelId: null,
                                reason: null,
                              })
                              await refreshVoice(active.serverId)
                            })
                          }}
                          onKeyUp={(e) => {
                            const volume = Number(e.currentTarget.value)
                            void perform(async () => {
                              await memberAction({
                                serverId: active.serverId,
                                userId: m.id,
                                action: 'volume',
                                volume,
                                enabled: null,
                                channelId: null,
                                reason: null,
                              })
                              await refreshVoice(active.serverId)
                            })
                          }}
                        />
                      </label>
                    ))}
                  <button
                    onClick={() =>
                      void perform(async () => {
                        for (const m of view.members)
                          if (m.id !== view.ownUserId)
                            await memberAction({
                              serverId: active.serverId,
                              userId: m.id,
                              action: 'volume',
                              volume: 100,
                              enabled: null,
                              channelId: null,
                              reason: null,
                            })
                        await refreshVoice(active.serverId)
                      }, 'Per-user volumes reset.')
                    }
                  >
                    Reset all per-user volumes
                  </button>
                </fieldset>
              )}
              <fieldset disabled={busy || applying}>
                <legend>Network & diagnostics</legend>
                <p>
                  {channel
                    ? `${channel.name} · ${channel.profile} · ${stats ? Math.round(stats.encoderBitrate / 1000) + ' kbps' : 'bitrate pending'}`
                    : 'Join voice to see the channel profile and bitrate.'}
                </p>
                {slider('jitterMin', 'Minimum jitter buffer (ms)', 20, 200, 10)}
                {slider('jitterMax', 'Maximum jitter buffer (ms)', 20, 200, 10)}
                <p>
                  More buffering tolerates network variation but adds delay. Changes take effect
                  during a pause in speech.
                </p>
                <button onClick={openDiagnostics}>Diagnostics · Ctrl+Shift+D</button>
              </fieldset>
            </details>

            <div className="audio-links" data-advanced={advanced}>
              {!advanced && (
                <button
                  ref={advancedButton}
                  disabled={blocked || !!testing}
                  onClick={() => setAdvanced(true)}
                >
                  Advanced audio
                </button>
              )}
              <details className="audio-disclosure audio-keys">
                <summary>
                  <ChevronRight size={16} /> Keyboard shortcuts
                </summary>
                <p>While Sideband is focused, outside text fields and dialogs.</p>
                <dl>
                  <dt>Mute</dt>
                  <dd>{shortcutLabel('mute')}</dd>
                  <dt>Deafen</dt>
                  <dd>{shortcutLabel('deafen')}</dd>
                  <dt>Previous channel</dt>
                  <dd>{shortcutLabel('previous')}</dd>
                  <dt>Next channel</dt>
                  <dd>{shortcutLabel('next')}</dd>
                </dl>
                <button onClick={() => openSettings('shortcuts')}>Global shortcuts</button>
                <SharingShortcut ptt={ptt.pending?.binding} />
              </details>

              {!advanced && draft.mode === 'ptt' && (
                <button
                  className="audio-scroll"
                  disabled={blocked || !!testing}
                  onClick={goToTalking}
                >
                  ↑ Talking
                </button>
              )}
              {advanced && (
                <button
                  disabled={busy || applying}
                  onClick={() => {
                    setAdvanced(false)
                    requestAnimationFrame(() => advancedButton.current?.focus())
                  }}
                >
                  Back to Audio
                </button>
              )}
            </div>
          </>
        )}
      </div>
      <footer>
        <div>
          {applyError || error ? (
            <p role="alert">
              {applyError
                ? 'Changes failed · Previous settings still active. ' + applyError
                : error}
            </p>
          ) : invalidDelay ? (
            <p role="alert">Use 0–2,000 ms in steps of 10.</p>
          ) : draft.jitterMin > draft.jitterMax ? (
            <p role="alert">Minimum jitter must not exceed maximum.</p>
          ) : (
            <p role="status">{applying ? 'Applying…' : dirty ? 'Not applied' : status}</p>
          )}
        </div>
        <button
          disabled={busy || applying}
          onClick={() => {
            if (dirty || ptt.capturing || ptt.error) discard()
            else close()
          }}
        >
          Cancel
        </button>
        <button
          ref={applyButton}
          className="primary"
          disabled={!canApply}
          onClick={() => void apply()}
        >
          {applyError ? 'Retry' : 'Apply'}
        </button>
      </footer>
      {(dirty || applying || ptt.capturing) && (
        <SettingsLeaveGuard
          kind="microphone"
          locked={applying || ptt.capturing}
          onReturn={() =>
            advanced
              ? processing.current?.querySelector('summary')?.focus()
              : talkingMode.current?.focus()
          }
          onDiscard={discard}
        />
      )}
      {checkingHeadset && (
        <HeadsetCheck
          devices={{ input: draft.input, output: draft.output }}
          onClose={() => setCheckingHeadset(false)}
          onComplete={(choices, next) => {
            setEnv(next)
            setDraft((pending) => ({ ...pending, ...choices }))
            setApplyError('')
            setCheckingHeadset(false)
            dismissHeadsetCheck()
          }}
        />
      )}
    </section>
  )
}
