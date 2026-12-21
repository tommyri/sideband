import { ActionMenu } from '../../components/ActionMenu'
import { AdminWindow } from '../settings/AdminWindow'
import { Ellipsis, MicOff, Signal } from 'lucide-react'
import { SettingsButton } from '../settings/SettingsButton'
import { QuickProfile } from '../profile/QuickProfile'
import { useJoinAudio } from './joinAudio'
import { MicrophoneButtons, LeaveButton } from './VoiceButtons'
import { StreamControls } from '../stream/StreamControls'
import './dock.css'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { openSettings } from '../settings/navigation'
import { environment } from '../settings/audio/store'
import { isTauri } from '../../lib/tauri'
import { useAppStore } from '../../store/app-store'
import { joinVoice, voiceControl } from './api'
import { runVoice, useVoiceStore } from './store'
import { useMicrophoneGuidance } from './microphone'
import { voiceShortcut } from './shortcuts'
import { serverName } from '../../lib/serverName'

const textInput = 'input, textarea, select, [contenteditable]:not([contenteditable="false"])'

function KeySetup({ needed, setup }: { needed: boolean; setup: () => void }) {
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
      <button className="button secondary key-setup" onClick={setup}>
        Set up key
      </button>
    )
  return (
    <dialog
      ref={dialog}
      className="voice-key-prompt"
      aria-labelledby="key-setup-title"
      aria-describedby="key-setup-detail"
      onCancel={(e) => {
        e.preventDefault()
        setPrompt(false)
      }}
    >
      <h2 id="key-setup-title">You joined with your mic off</h2>
      <p id="key-setup-detail">Choose a push-to-talk key to speak.</p>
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
  )
}

export function VoiceDock() {
  const audio = useRef<HTMLButtonElement>(null)
  const [inviting, setInviting] = useState<string | null>(null)
  const [showName, setShowName] = useState(false)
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
  useEffect(() => {
    const shortcut = (event: KeyboardEvent) => {
      const action = voiceShortcut(event)
      if (!action || event.repeat || document.querySelector('dialog[open]')) return
      if (event.target instanceof Element && event.target.closest(textInput)) return
      const state = useVoiceStore.getState()
      if (state.busy) return
      if (action === 'mute' || action === 'deafen') {
        if (state.recovery) return
        event.preventDefault()
        const current = state.active ?? useJoinAudio.getState()
        if (action === 'mute' && current.deafened) return
        const key = action === 'mute' ? 'muted' : 'deafened'
        if (state.active) void runVoice(() => voiceControl(action, !current[key]))
        else useJoinAudio.setState({ [key]: !current[key] })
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
  // Keep the last actual call state, including tray and shortcut changes, as
  // the next join's preparation. Never mirror a server mute into a self mute.
  const muted = active?.muted
  const deafened = active?.deafened
  useLayoutEffect(() => {
    if (muted !== undefined && deafened !== undefined) useJoinAudio.setState({ muted, deafened })
  }, [muted, deafened])
  const reconnecting = !!active && server?.status.kind === 'reconnecting'
  const connection =
    server?.status.kind === 'connected'
      ? active?.ready
        ? 'Voice connected'
        : 'Rejoining voice'
      : reconnecting
        ? 'Reconnecting'
        : 'Offline'
  const stateLabel =
    connection !== 'Voice connected'
      ? connection + ' · Mic off'
      : mic.needsKey
        ? 'Mic off · No key assigned'
        : mic.label === 'Voice activation'
          ? 'Voice activation · Listening'
          : mic.label === 'Muted'
            ? 'Muted · Mic off'
            : mic.label === 'Listen only'
              ? 'Listen only · Mic off'
              : mic.label.startsWith('Hold ')
                ? mic.label + ' to speak'
                : mic.label
  const room = channel?.name ?? 'Voice'
  const details = [
    server && serverName(server),
    room,
    channel?.profile,
    own && (own.displayName || own.username),
    stats && `${Math.round(stats.encoderBitrate / 1000)} kbps · ${stats.rttMs} ms network RTT`,
  ]
    .filter(Boolean)
    .join(' · ')
  return (
    <>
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
      {!error && !notice && route && active && (
        <p className="call-route" role="status">
          {route}
        </p>
      )}
      {inviting && inviting === server?.id && view?.canCreateInvites && (
        <AdminWindow
          key={inviting}
          initial="invites"
          summary={server}
          view={view}
          close={() => setInviting(null)}
        />
      )}
      <div className="voice-dock-container">
        <section className="voice-dock" aria-label="Account controls">
          <QuickProfile />
          {!call && <MicrophoneButtons />}
          <SettingsButton />
        </section>
      </div>
      {call && (
        <div className="voice-dock-container" data-in-voice>
          <section className="voice-dock" aria-label="Voice controls">
            {recovery && !reconnecting && (
              <div className="recovery-dock">
                <MicOff size={20} aria-hidden="true" />
                <div className="recovery-room" role="status">
                  <strong title={recovery.name}>{channel?.name ?? recovery.name}</strong>
                  <span>
                    {server?.status.kind === 'reconnecting'
                      ? 'Reconnecting · Mic off'
                      : recovery.phase === 'waiting'
                        ? 'Rejoining voice… · Mic off'
                        : joining?.serverId === recovery.serverId &&
                            joining.channelId === recovery.channelId
                          ? 'Joining voice… · Mic off'
                          : !channel?.canJoin
                            ? 'Room unavailable · Mic off'
                            : 'Voice disconnected · Mic off'}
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
                  <LeaveButton label />
                )}
              </div>
            )}
            {active && (!recovery || reconnecting) && (
              <>
                <button
                  className="call-identity"
                  onFocus={(e) => {
                    const label = e.currentTarget.querySelector('strong')
                    setShowName(!!label && label.scrollWidth > label.clientWidth)
                  }}
                  onBlur={() => setShowName(false)}
                  onKeyDown={(e) => {
                    if (e.key === 'Escape' && showName) {
                      e.preventDefault()
                      setShowName(false)
                    }
                  }}
                  title={details}
                  aria-label={`Return to ${room}`}
                  aria-description={details}
                  onClick={() => {
                    const app = useAppStore.getState()
                    if (app.selectedServerId !== active.serverId) app.selectServer(active.serverId)
                    useVoiceStore.getState().select(active.serverId, active.channelId)
                  }}
                >
                  <Signal
                    aria-hidden="true"
                    size={20}
                    className={
                      server?.status.kind !== 'connected' || (stats && stats.rttMs > 300)
                        ? 'poor'
                        : stats && stats.rttMs > 150
                          ? 'fair'
                          : undefined
                    }
                  />
                  <span>
                    <span role="status" className="call-status" title={mic.guidance}>
                      {stateLabel}
                    </span>
                    <strong>{room}</strong>
                  </span>
                </button>
                {showName && (
                  <span className="call-tooltip" role="tooltip">
                    {room}
                  </span>
                )}
                {!reconnecting && <MicrophoneButtons />}
                {!reconnecting && (
                  <StreamControls
                    key={`${active.serverId}:${active.channelId}`}
                    server={active.serverId}
                    channel={active.channelId}
                    connected={server?.status.kind === 'connected'}
                  />
                )}
                {!reconnecting && (
                  <ActionMenu
                    label="More voice actions"
                    ref={audio}
                    className="button secondary voice-more"
                    actions={[
                      {
                        label: 'Audio settings',
                        onSelect: () =>
                          openSettings(
                            'audio',
                            mic.needsKey || mic.label === 'Key unavailable'
                              ? { audioFocus: 'binding' }
                              : undefined,
                          ),
                      },
                      {
                        label: 'Invite friends',
                        hidden: !view?.canCreateInvites || !!channel?.inviteOnly,
                        onSelect: () => setInviting(active.serverId),
                      },
                    ]}
                  >
                    <Ellipsis size={20} />
                  </ActionMenu>
                )}
                <LeaveButton label={reconnecting} />
                <KeySetup
                  needed={mic.needsKey}
                  key={JSON.stringify([active.serverId, active.channelId])}
                  setup={() => {
                    audio.current?.focus()
                    openSettings('audio', { audioFocus: 'binding' })
                  }}
                />
                {reconnecting && (
                  <span className="sr-only" role="status">
                    {mic.guidance}
                  </span>
                )}
              </>
            )}
          </section>
        </div>
      )}
    </>
  )
}
