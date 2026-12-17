import { ChevronRight, Mic, Square } from 'lucide-react'
import { useAppStore } from '../../../store/app-store'
import { TalkKey } from './TalkKey'
import { useTalkBinding, useMicrophoneGuidance } from '../../voice/microphone'
import { SharingShortcut } from './SharingShortcut'
import { shortcutLabel } from '../../voice/shortcuts'
import './audio.css'
import { openDiagnostics } from '../../diagnostics/api'
import { openSettings, requestSettingsLeave } from '../navigation'
import { SettingsLeaveGuard } from '../SettingsLeaveGuard'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { useVoiceStore, refreshVoice } from '../../voice/store'
import { memberAction } from '../../voice/api'
import {
  acknowledgeVoiceActivation,
  audioLevel,
  defaults,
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
function message(error: unknown) {
  return error && typeof error === 'object' && 'message' in error
    ? String(error.message)
    : String(error)
}
function InputMeter({ testing, active }: { testing: boolean; active: boolean }) {
  const [level, setLevel] = useState(-96)
  useEffect(() => {
    let live = true
    if (!active && !testing) return
    const report = (value: number) => {
      if (live) setLevel(value)
    }
    const unlisten = testing ? onAudioLevel(report).catch(() => () => {}) : undefined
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
  }, [active, testing])
  return (
    <div className="audio-meter">
      <meter
        aria-label="Microphone input level"
        min={-96}
        max={0}
        value={active || testing ? level : -96}
      />
      <span>{active || testing ? `${Math.round(level)} dBFS` : 'Ready'}</span>
    </div>
  )
}
export type AudioSettingsFocus = 'microphone' | 'talkingMode' | 'binding'

export function AudioSettings({
  close,
  initialFocus,
}: {
  close: () => void
  initialFocus?: AudioSettingsFocus
}) {
  const microphone = useRef<HTMLSelectElement>(null)
  const keyButton = useRef<HTMLButtonElement>(null)
  const talkingMode = useRef<HTMLSelectElement>(null)
  const refreshFocus = useRef<HTMLButtonElement | null>(null)
  const processing = useRef<HTMLDetailsElement>(null)
  const applyButton = useRef<HTMLButtonElement>(null)
  const restoreApplyFocus = useRef(false)
  const advancedButton = useRef<HTMLButtonElement>(null)
  const [advanced, setAdvanced] = useState(false)
  const [applying, setApplying] = useState(false)
  const [applyError, setApplyError] = useState('')
  const appleProcessing = useRef<HTMLInputElement>(null)
  const [env, setEnv] = useState<AudioEnvironment | null>(null)
  const [draft, setDraft] = useState<AudioPreferences>(defaults)
  const [error, setError] = useState('')
  const [status, setStatus] = useState('')
  const [busy, setBusy] = useState(false)
  const [testing, setTesting] = useState<'mic' | 'output' | 'calibrate' | null>(null)
  const localTest = useRef<{ stopping: boolean } | null>(null)
  const [capturing, setCapturing] = useState(false)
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
  const binding = useTalkBinding(draft.binding)
  const globalSetup =
    binding.kind === 'unavailable' || (env?.systemBinding && binding.kind === 'missing')
  const keyNeeded =
    draft.mode === 'ptt' && (binding.kind === 'missing' || binding.kind === 'unavailable')
  const canApply =
    !busy &&
    !applying &&
    !capturing &&
    draft.jitterMin <= draft.jitterMax &&
    (draft.mode !== 'ptt' ||
      binding.kind === 'local' ||
      binding.kind === 'global' ||
      // Let a member replace a broken global shortcut in Advanced audio before removing it.
      (advanced && binding.kind === 'unavailable' && !!draft.binding))
  const modePending = !!env && draft.mode !== saved.mode
  const dirty =
    !!env &&
    (Object.keys(defaults) as (keyof AudioPreferences)[]).some((key) => saved[key] !== draft[key])
  useEffect(() => {
    let live = true
    void environment()
      .then((e) => {
        if (live) {
          setEnv(e)
          setDraft(e.preferences)
          if (initialFocus === 'binding' && !e.systemBinding && e.preferences.mode === 'ptt')
            setCapturing(true)
        }
      })
      .catch((e) => {
        if (live) setError(message(e))
      })
    return () => {
      live = false
      if (localTest.current) {
        localTest.current = null
        void stopAudioTest().catch(() => {})
      }
    }
  }, [initialFocus])
  const ready = env !== null
  useLayoutEffect(() => {
    if (!initialFocus || !ready) return
    if (initialFocus === 'microphone' && microphone.current?.disabled) {
      setAdvanced(true)
      if (processing.current) processing.current.open = true
    } else {
      const target =
        initialFocus === 'microphone'
          ? microphone.current
          : initialFocus === 'binding'
            ? keyButton.current
            : talkingMode.current
      target?.focus()
    }
  }, [initialFocus, ready])
  useLayoutEffect(() => {
    if (advanced) {
      const target =
        initialFocus === 'microphone' && microphone.current?.disabled
          ? appleProcessing.current
          : processing.current?.querySelector('summary')
      target?.focus()
    }
  }, [advanced, initialFocus])
  useLayoutEffect(() => {
    if (applying || !restoreApplyFocus.current) return
    restoreApplyFocus.current = false
    const target = applyError ? applyButton.current : talkingMode.current
    target?.focus()
  }, [applying, applyError])
  useLayoutEffect(() => {
    if (modePending && keyNeeded) keyButton.current?.focus()
  }, [modePending, keyNeeded])
  useLayoutEffect(() => {
    if (!busy && refreshFocus.current) {
      refreshFocus.current.focus()
      refreshFocus.current = null
    }
  }, [busy])
  function showAdvanced() {
    requestSettingsLeave(() => {
      if (processing.current) processing.current.open = true
      setCapturing(false)
      setAdvanced(true)
    })
  }
  async function apply() {
    if (!canApply) return
    restoreApplyFocus.current = !advanced
    setApplying(true)
    setApplyError('')
    setError('')
    setStatus('')
    try {
      await save(draft)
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
  async function test(kind: 'mic' | 'output' | 'calibrate') {
    if (active || busy || applying || localTest.current) return
    const run = { stopping: false }
    localTest.current = run
    setTesting(kind)
    setBusy(true)
    setError('')
    setStatus('')
    try {
      const threshold = await testAudio(draft, kind)
      if (localTest.current !== run) return
      if (kind === 'calibrate') change('threshold', Math.round(threshold))
      setStatus(
        kind === 'calibrate'
          ? 'Calibration complete. Apply to save the new threshold.'
          : 'Local audio test complete.',
      )
    } catch (e) {
      if (localTest.current !== run) return
      if (run.stopping && message(e) === 'Audio test stopped')
        setStatus('Local audio test stopped.')
      else setError(message(e))
    } finally {
      if (localTest.current === run) {
        localTest.current = null
        setTesting(null)
        setBusy(false)
      }
    }
  }
  async function stopTest() {
    const run = localTest.current
    if (!run || run.stopping) return
    run.stopping = true
    try {
      await stopAudioTest()
    } catch (e) {
      run.stopping = false
      setError(message(e))
    }
  }
  const defaultMic = env?.devices.find((d) => d.id === env.defaultInput && d.input)?.name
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
  const guidance =
    env?.microphone === 'Denied'
      ? 'Microphone access is off. Allow Sideband in your system’s privacy settings.'
      : mic.needsKey && env?.systemBinding
        ? 'Choose a push-to-talk shortcut in your system settings.'
        : mic.guidance
  const keyControl = (
    <TalkKey
      buttonRef={keyButton}
      binding={draft.binding}
      mouse={!!env?.mouse}
      disabled={busy || applying || !!env?.systemBinding}
      capturing={capturing}
      onCapture={setCapturing}
      onChange={(code) => change('binding', code)}
    />
  )
  return (
    <section
      className="personal-audio"
      data-binding-capture={capturing}
      onKeyDown={(event) => {
        if (event.key === 'Escape' && capturing) {
          event.preventDefault()
          event.stopPropagation()
          setCapturing(false)
        }
      }}
    >
      <div className="personal-audio-body">
        {!env ? (
          !error && <p role="status">Loading audio devices…</p>
        ) : (
          <>
            <div hidden={advanced}>
              <fieldset className="audio-basics" disabled={busy || applying}>
                <legend className="sr-only">Audio preferences</legend>
                {(['input', 'output'] as const).map((key) => (
                  <label key={key}>
                    {key === 'input' ? 'Microphone' : 'Output device'}
                    <select
                      ref={key === 'input' ? microphone : undefined}
                      aria-label={key === 'input' ? 'Microphone' : 'Output device'}
                      disabled={draft.apple}
                      value={draft[key] ?? ''}
                      onChange={(e) => change(key, e.target.value || null)}
                    >
                      <option value="">
                        System default{key === 'input' && defaultMic ? ` · ${defaultMic}` : ''}
                      </option>
                      {draft[key] && !env.devices.some((d) => d.id === draft[key]) && (
                        <option value={draft[key]}>Unavailable device — choose another</option>
                      )}
                      {env.devices
                        .filter((d) => d[key])
                        .map((d) => (
                          <option key={d.id} value={d.id}>
                            {d.name}
                          </option>
                        ))}
                    </select>
                  </label>
                ))}
                <label className="talking-mode-field">
                  Talking mode
                  <select
                    ref={talkingMode}
                    aria-label="Talking mode"
                    value={draft.mode}
                    onChange={(e) => {
                      setCapturing(false)
                      change('mode', e.target.value)
                    }}
                  >
                    <option value="ptt">Push-to-talk</option>
                    <option value="vad">Voice activation</option>
                  </select>
                </label>
              </fieldset>
              <section className="audio-mode-panel" aria-label="Microphone mode">
                <div aria-live="polite">
                  <strong>
                    <Mic size={18} aria-hidden="true" />
                    Active now · {modeNames[saved.mode]}
                  </strong>
                  <p>{guidance}</p>
                </div>
                <div className="audio-mode-action">
                  {applyError ? (
                    <p role="alert">Couldn’t apply the change. {applyError}</p>
                  ) : draft.mode === 'ptt' && keyNeeded && globalSetup ? (
                    <>
                      <p>
                        {env.systemBinding
                          ? 'Push-to-talk needs a key.'
                          : 'Check your shortcut permissions.'}
                      </p>
                      <button ref={keyButton} onClick={() => openSettings('shortcuts')}>
                        Global shortcuts
                      </button>
                    </>
                  ) : draft.mode === 'ptt' &&
                    (binding.kind === 'missing' || binding.kind === 'local') ? (
                    <>
                      {keyNeeded && !capturing && (
                        <p>
                          {modePending ? 'Push-to-talk needs a key.' : 'Your microphone is off.'}
                        </p>
                      )}
                      {!advanced && keyControl}
                    </>
                  ) : modePending ? (
                    <span>Selected · {modeNames[draft.mode]}</span>
                  ) : env.openMicrophoneRemoved && !dirty ? (
                    <>
                      <p>Voice activation has replaced Open microphone.</p>
                      <button
                        disabled={busy}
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
                  ) : (
                    <p>This mode is in use.</p>
                  )}
                  {dirty && !keyNeeded && !capturing && (
                    <button
                      ref={applyButton}
                      className="button primary"
                      disabled={!canApply}
                      onClick={() => void apply()}
                    >
                      {applyError ? 'Retry' : 'Apply settings'}
                    </button>
                  )}
                </div>
              </section>
              <section className="audio-check" aria-label="Microphone check">
                <div className="audio-check-summary">
                  <div>
                    <strong>Microphone check</strong>
                    <p id="mic-check-hint">
                      {active
                        ? 'Leave voice to run a local mic check.'
                        : 'Use headphones. This 10-second check plays your mic back locally after a one-second delay.'}
                    </p>
                  </div>
                  <button
                    ref={advancedButton}
                    className="button secondary"
                    disabled={busy || applying}
                    onClick={showAdvanced}
                  >
                    Advanced audio
                  </button>
                </div>
                {!active && (
                  <div className="audio-local-test">
                    {testing ? (
                      <button className="button secondary" onClick={() => void stopTest()}>
                        <Square size={14} /> Stop test
                      </button>
                    ) : (
                      <button
                        className="button secondary"
                        aria-describedby="mic-check-hint"
                        disabled={busy || applying}
                        onClick={() => void test('mic')}
                      >
                        <Mic size={17} /> Check mic
                      </button>
                    )}
                    <InputMeter
                      active={false}
                      testing={testing === 'mic' || testing === 'calibrate'}
                    />
                  </div>
                )}
              </section>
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
                <SharingShortcut ptt={draft.binding} />
              </details>
            </div>
            <details hidden={!advanced} ref={processing} className="audio-disclosure">
              <summary>
                <ChevronRight size={16} /> Advanced processing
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
            </details>
            <details hidden={!advanced} className="audio-disclosure">
              <summary>
                <ChevronRight size={16} /> More audio controls
              </summary>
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

                <button disabled={!!active} onClick={() => void test('output')}>
                  Test output
                </button>
              </fieldset>
              <fieldset disabled={busy || applying}>
                <legend>Talking controls</legend>
                {advanced && active && <InputMeter active testing={false} />}
                <button
                  onClick={(event) => {
                    event.currentTarget.focus()
                    openSettings('shortcuts')
                  }}
                >
                  Global shortcuts
                </button>
                {draft.mode === 'ptt' && (
                  <>
                    {slider('releaseMs', 'Release delay (ms)', 0, 2000, 10)}
                    {advanced && !env.systemBinding && keyControl}
                    {draft.binding && binding.kind === 'global' && (
                      <button disabled={capturing} onClick={() => change('binding', '')}>
                        Clear in-app key
                      </button>
                    )}
                    <p>
                      In-app keys work while Sideband is focused, outside text fields and dialogs.
                      Global shortcuts take priority when configured.
                    </p>
                    {env.systemBinding && (
                      <p>
                        Set the global binding in your system’s shortcut settings; this backend does
                        not support key capture.
                      </p>
                    )}
                    {env.permission && (
                      <p>
                        Global PTT requires {env.permission}. Use Global shortcuts to configure
                        listening.
                      </p>
                    )}
                    {env.limitations.map((s, i) => (
                      <p key={i}>{s}</p>
                    ))}
                  </>
                )}
                {draft.mode === 'vad' && (
                  <>
                    {slider('threshold', 'Activation threshold (dBFS)', -96, 0)}
                    {slider('hangoverMs', 'Quiet hangover (ms)', 0, 5000, 10)}
                    <button disabled={!!active} onClick={() => void test('calibrate')}>
                      Auto-calibrate · stay quiet for 2 seconds
                    </button>
                    <p>
                      Calibration listens locally to background noise and sets the threshold 12 dB
                      above its median. Leave voice first.
                    </p>
                  </>
                )}
              </fieldset>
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
          </>
        )}
        {error && <p role="alert">{error}</p>}
        {status && <p role="status">{status}</p>}
      </div>
      {advanced && (
        <footer>
          {applyError && <p role="alert">Couldn’t apply the change. {applyError}</p>}
          {testing && (
            <button className="button secondary" onClick={() => void stopTest()}>
              <Square size={14} /> Stop test
            </button>
          )}
          <button
            className="button secondary"
            disabled={applying}
            onClick={() => {
              setCapturing(false)
              setAdvanced(false)
              requestAnimationFrame(() => advancedButton.current?.focus())
            }}
          >
            Back to audio
          </button>
          {dirty ? (
            <button className="button primary" disabled={!canApply} onClick={() => void apply()}>
              {applyError ? 'Retry' : 'Apply settings'}
            </button>
          ) : (
            <button className="button primary" onClick={close}>
              Done
            </button>
          )}
        </footer>
      )}
      {(modePending || applying || (ready && draft.binding !== saved.binding)) && (
        <SettingsLeaveGuard
          kind="microphone"
          locked={applying}
          onReturn={() => talkingMode.current?.focus()}
          onDiscard={() => {
            change('mode', saved.mode)
            change('binding', saved.binding)
            setCapturing(false)
          }}
        />
      )}
    </section>
  )
}
