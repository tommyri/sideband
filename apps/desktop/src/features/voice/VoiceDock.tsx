import {
  ChevronDown,
  Headphones,
  HeadphoneOff,
  Mic,
  MicOff,
  PhoneOff,
  SlidersHorizontal,
} from 'lucide-react'
import { StreamControls } from '../stream/StreamControls'
import './microphone.css'
import '../settings/leave-guard.css'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { openSettings } from '../settings/navigation'
import { environment, useAudioStore } from '../settings/audio/store'
import { isTauri } from '../../lib/tauri'
import { useAppStore } from '../../store/app-store'
import { joinVoice, leaveVoice, voiceControl } from './api'
import { runVoice, useVoiceStore } from './store'
import { useMicrophoneGuidance } from './microphone'
import { voiceShortcut } from './shortcuts'
import { serverName } from '../../lib/serverName'

const textInput = 'input, textarea, select, [contenteditable]:not([contenteditable="false"])'

function ptt(enabled: boolean) {
  void voiceControl('ptt', enabled).catch(() => {
    if (enabled) useVoiceStore.setState({ error: 'Could not open the microphone gate.' })
  })
}
function KeySetup({ needed, room, setup }: { needed: boolean; room: string; setup: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [prompt, setPrompt] = useState(true)
  useLayoutEffect(() => {
    if (!needed || !prompt) return
    const node = dialog.current
    node?.showModal()
    node?.querySelector('button')?.focus()
    return () => node?.close()
  }, [prompt, needed])
  if (!needed) return null
  if (!prompt)
    return (
      <button className="button secondary" onClick={setup}>
        Set up key
      </button>
    )
  return (
    <>
      <span className="microphone-status">Mic off</span>
      <dialog
        ref={dialog}
        className="settings-leave-guard"
        aria-labelledby="key-setup-title"
        aria-describedby="key-setup-detail"
        onCancel={(e) => {
          e.preventDefault()
          setPrompt(false)
        }}
      >
        <h2 id="key-setup-title">Set up push-to-talk</h2>
        <p id="key-setup-detail">
          You’re in {room}. You can listen, but your microphone stays off until you set up and hold
          a key.
        </p>
        <div>
          <button
            className="button primary"
            onClick={() => {
              dialog.current?.close()
              setPrompt(false)
              setup()
            }}
          >
            Set up key
          </button>
          <button className="button secondary" onClick={() => setPrompt(false)}>
            Later
          </button>
        </div>
      </dialog>
    </>
  )
}

export function VoiceDock() {
  const audio = useRef<HTMLButtonElement>(null)
  const preferences = useAudioStore((s) => s.preferences)
  useEffect(() => {
    if (isTauri()) void environment().catch(() => {})
  }, [])
  const active = useVoiceStore((s) => s.active)
  const recovery = useVoiceStore((s) => s.recovery)
  const joining = useVoiceStore((s) => s.joining)
  const busy = useVoiceStore((s) => s.busy)
  const error = useVoiceStore((s) => s.error)
  const notice = useVoiceStore((s) => s.deviceNotice)
  const route = useVoiceStore((s) => s.deviceRoute)
  const stats = useVoiceStore((s) => (active ? s.stats[active.serverId] : undefined))
  const call = recovery ?? active
  const view = useVoiceStore((s) => (call ? s.views[call.serverId] : undefined))
  const servers = useAppStore((s) => s.servers)
  const server = servers.find((s) => s.id === call?.serverId)
  const channel = view?.channels.find((c) => c.id === call?.channelId)
  const own = view?.members.find((m) => m.id === view.ownUserId)
  const mic = useMicrophoneGuidance({
    server: active?.serverId,
    view,
    channel,
    connection: server?.status.kind,
  })
  const canTalk = mic.inAppPtt && !busy && !recovery
  useEffect(() => {
    const shortcut = (event: KeyboardEvent) => {
      const action = voiceShortcut(event)
      if (!action || event.repeat || document.querySelector('dialog[open]')) return
      if (event.target instanceof Element && event.target.closest(textInput)) return
      const state = useVoiceStore.getState()
      if (state.busy) return
      if (state.active && (action === 'mute' || action === 'deafen')) {
        event.preventDefault()
        const enabled = action === 'mute' ? !state.active.muted : !state.active.deafened
        void runVoice(() => voiceControl(action, enabled))
      }
      if (action === 'previous' || action === 'next') {
        const server = useAppStore.getState().selectedServerId
        const channels = server
          ? state.views[server]?.channels.filter((c) => c.kind === 2 || c.roomChat)
          : undefined
        if (!server || !channels?.length) return
        event.preventDefault()
        const index = channels.findIndex((c) => c.id === state.selected[server])
        const next =
          channels[
            action === 'next'
              ? (index + 1) % channels.length
              : (Math.max(index, 0) + channels.length - 1) % channels.length
          ]
        if (next) state.select(server, next.id)
      }
    }
    window.addEventListener('keydown', shortcut)
    return () => window.removeEventListener('keydown', shortcut)
  }, [])
  useEffect(() => {
    if (!canTalk) return
    let bindingHeld = false
    const matches = (event: KeyboardEvent | PointerEvent) =>
      'code' in event
        ? event.code === preferences.binding
        : `Mouse${event.button}` === preferences.binding
    const down = (event: KeyboardEvent | PointerEvent) => {
      if (
        event.defaultPrevented ||
        !matches(event) ||
        ('repeat' in event && event.repeat) ||
        document.querySelector('dialog[open]')
      )
        return
      if (event.target instanceof Element) {
        if (event.target.closest(textInput)) return
        const activatesControl =
          'key' in event ? event.key === ' ' || event.key === 'Enter' : event.button === 0
        if (activatesControl && event.target.closest('button,summary,a[href]')) return
      }
      event.preventDefault()
      bindingHeld = true
      ptt(true)
    }
    const release = () => {
      if (!bindingHeld) return
      bindingHeld = false
      ptt(false)
    }
    const up = (event: KeyboardEvent | PointerEvent) => {
      if (matches(event)) release()
    }
    const cancel = () => {
      if (preferences.binding.startsWith('Mouse')) release()
    }
    const hide = () => {
      if (document.hidden) release()
    }
    window.addEventListener('blur', release)
    document.addEventListener('visibilitychange', hide)
    window.addEventListener('keydown', down)
    window.addEventListener('keyup', up)
    window.addEventListener('pointerdown', down)
    window.addEventListener('pointerup', up)
    window.addEventListener('pointercancel', cancel)
    return () => {
      release()
      window.removeEventListener('blur', release)
      document.removeEventListener('visibilitychange', hide)
      window.removeEventListener('keydown', down)
      window.removeEventListener('keyup', up)
      window.removeEventListener('pointerdown', down)
      window.removeEventListener('pointerup', up)
      window.removeEventListener('pointercancel', cancel)
    }
  }, [preferences.binding, canTalk, active?.serverId, active?.channelId])
  if (!call && !error && !notice) return null
  const reconnecting = !!active && server?.status.kind === 'reconnecting'
  async function leave() {
    try {
      await leaveVoice()
    } finally {
      if (recovery) useVoiceStore.setState({ recovery: null })
    }
  }
  return (
    <div className="voice-dock-container">
      {(error || notice) && (
        <div className="voice-feedback">
          <p role={error ? 'alert' : 'status'}>{error || notice}</p>
          <button
            aria-label="Dismiss voice notice"
            onClick={() => useVoiceStore.setState({ error: '', deviceNotice: '' })}
          >
            ×
          </button>
        </div>
      )}
      {recovery && !reconnecting && (
        <section className="voice-dock recovery-dock" aria-label="Voice controls">
          <MicOff size={20} aria-hidden="true" />
          <div className="recovery-room" role="status">
            <strong title={recovery.name}>
              {server?.status.kind === 'reconnecting'
                ? 'Voice paused'
                : recovery.phase === 'waiting'
                  ? 'Rejoining voice'
                  : joining?.serverId === recovery.serverId &&
                      joining.channelId === recovery.channelId
                    ? 'Joining voice'
                    : !channel?.canJoin
                      ? 'Room unavailable'
                      : 'Couldn’t rejoin voice'}{' '}
              · {channel?.name ?? recovery.name}
            </strong>
            <span>
              {server?.status.kind === 'connected' && recovery.phase === 'waiting'
                ? 'Checking microphone status…'
                : 'Your microphone is off.'}
            </span>
          </div>
          {recovery.phase === 'rejoin' && channel?.canJoin && (
            <button
              className="button primary"
              disabled={busy || server?.status.kind !== 'connected'}
              onClick={() =>
                void runVoice(
                  () => joinVoice(recovery.serverId, recovery.channelId, recovery),
                  recovery,
                )
              }
            >
              Rejoin voice
            </button>
          )}
          {recovery.phase === 'rejoin' ? (
            <button
              className="button secondary"
              disabled={busy}
              onClick={() => useVoiceStore.setState({ recovery: null, error: '' })}
            >
              Dismiss
            </button>
          ) : (
            <button
              className="button call-leave"
              disabled={busy}
              onClick={() => void runVoice(leave)}
            >
              <PhoneOff size={16} /> Leave voice
            </button>
          )}
        </section>
      )}
      {active && (!recovery || reconnecting) && (
        <section className="voice-dock" aria-label="Voice controls">
          {reconnecting && (
            <p role="status" className="call-route">
              {mic.guidance}
            </p>
          )}
          <details className="call-identity">
            <summary title="Voice details">
              <span className="call-status">
                <span
                  className={`quality-dot ${server?.status.kind === 'connected' ? (stats && stats.rttMs > 300 ? 'poor' : stats && stats.rttMs > 150 ? 'fair' : 'good') : 'poor'}`}
                  aria-hidden="true"
                />
                {server?.status.kind === 'connected'
                  ? active.ready
                    ? 'In voice'
                    : 'Rejoining voice'
                  : server?.status.kind === 'reconnecting'
                    ? 'Reconnecting'
                    : 'Offline'}
                <ChevronDown size={14} />
              </span>
              <strong title={channel?.name}>{channel?.name ?? 'Voice'}</strong>
            </summary>
            <div className="call-info">
              <span>
                {server && serverName(server)} / {channel?.name ?? 'Voice'} ·{' '}
                {channel?.profile ?? 'voice'}
              </span>
              {own && (
                <span>
                  {own.displayName || own.username} · @{own.username}
                </span>
              )}
              <span>
                {stats
                  ? `${Math.round(stats.encoderBitrate / 1000)} kbps · ${stats.rttMs} ms network RTT`
                  : 'Measuring connection…'}
              </span>
            </div>
          </details>
          <StreamControls
            key={`${active.serverId}:${active.channelId}`}
            server={active.serverId}
            channel={active.channelId}
            connected={server?.status.kind === 'connected'}
          />
          <KeySetup
            needed={mic.needsKey}
            key={JSON.stringify([active.serverId, active.channelId])}
            room={channel?.name ?? 'voice'}
            setup={() => {
              audio.current?.focus()
              openSettings('audio', { audioFocus: 'binding' })
            }}
          />
          {!mic.needsKey && (
            <span
              role="status"
              className="microphone-status"
              data-transmitting={mic.transmitting}
              title={
                mic.transmitting ? 'Your microphone is transmitting to this channel.' : mic.guidance
              }
            >
              {mic.label}
            </span>
          )}
          <div className="call-actions">
            <button
              className="button secondary"
              aria-pressed={active.muted}
              aria-label={active.muted ? 'Unmute' : 'Mute'}
              title={active.muted ? 'Unmute' : 'Mute'}
              disabled={busy || server?.status.kind !== 'connected'}
              onClick={() => void runVoice(() => voiceControl('mute', !active.muted))}
            >
              {active.muted ? <MicOff size={16} /> : <Mic size={16} />}
              <span>{active.muted ? 'Unmute' : 'Mute'}</span>
            </button>
            <button
              className="button secondary"
              aria-pressed={active.deafened}
              aria-label={active.deafened ? 'Undeafen' : 'Deafen'}
              title={active.deafened ? 'Undeafen' : 'Deafen'}
              disabled={busy || server?.status.kind !== 'connected'}
              onClick={() => void runVoice(() => voiceControl('deafen', !active.deafened))}
            >
              {active.deafened ? <HeadphoneOff size={16} /> : <Headphones size={16} />}
              <span>{active.deafened ? 'Undeafen' : 'Deafen'}</span>
            </button>
            <button
              className="button secondary"
              ref={audio}
              aria-label="Audio settings"
              title="Personal audio settings"
              onClick={(event) => {
                event.currentTarget.focus()
                openSettings('audio')
              }}
            >
              <SlidersHorizontal size={16} /> <span>Audio</span>
            </button>
            <button
              className="button call-leave"
              aria-label="Leave voice"
              title="Leave voice"
              disabled={busy}
              onClick={() => void runVoice(leave)}
            >
              <PhoneOff size={16} /> <span>Leave voice</span>
            </button>
          </div>
          {route && (
            <p className="call-route" role="status">
              {route}
            </p>
          )}
        </section>
      )}
    </div>
  )
}
