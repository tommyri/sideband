import { ActionMenu } from '../../components/ActionMenu'
import { openAdmin } from '../settings/useAdmin'
import { AudioLines, Ellipsis, MicOff, Signal, Volume2 } from 'lucide-react'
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
import { voiceControl } from './api'
import { failureSentence, joinRoom, runVoice, useVoiceStore, waitingJoin } from './store'
import { FailedBar, JoiningBar, VoiceBar, VoiceMessage } from './VoiceBar'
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
  const [showName, setShowName] = useState(false)
  useEffect(() => {
    if (isTauri()) void environment().catch(() => {})
  }, [])
  const active = useVoiceStore((s) => s.active)
  const recovery = useVoiceStore((s) => s.recovery)
  const waiting = useVoiceStore(waitingJoin)
  const failed = useVoiceStore((s) => s.failed)
  const announcement = useVoiceStore((s) => s.announcement)
  const busy = useVoiceStore((s) => s.busy)
  const error = useVoiceStore((s) => s.error)
  const notice = useVoiceStore((s) => s.deviceNotice)
  const route = useVoiceStore((s) => (s.deviceRoute === s.routeDismissed ? '' : s.deviceRoute))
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
      if (action === 'mute' || action === 'deafen') {
        if (state.busy || state.recovery || waitingJoin(state)) return
        event.preventDefault()
        const current = state.active ?? useJoinAudio.getState()
        if (action === 'mute' && current.deafened) return
        const key = action === 'mute' ? 'muted' : 'deafened'
        if (state.active)
          void runVoice(
            () => voiceControl(action, !current[key]),
            `Couldn’t ${current[key] ? 'un' : ''}${action}`,
          )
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
  const connected = connection === 'Voice connected'
  const talking = connected && mic.transmitting
  // Only what stops your voice. Talking and listening are normal, so the icon shows them.
  const micOff = !connected
    ? connection + ' · Mic off'
    : mic.needsKey
      ? 'Mic off · No key assigned'
      : talking || mic.label === 'Voice activation' || mic.label.startsWith('Hold ')
        ? ''
        : mic.label
  const slow = connected && !!stats && stats.rttMs > 150
  const trouble = !connected || slow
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
  const inVoice = waiting ? waiting.shown : !!call
  // A server can refuse a switch before voice leaves the old room.
  const problem = error || (failed && active ? failureSentence(failed) : '')
  const calm = notice || (active ? route : '')
  return (
    <>
      <div className="voice-dock-container">
        <section className="voice-dock" aria-label="Account controls">
          <QuickProfile />
          {!inVoice && <MicrophoneButtons />}
          <SettingsButton />
        </section>
      </div>
      <VoiceBar inVoice={inVoice} failed={!!failed && !inVoice}>
        <p className="sr-only" role="status" data-testid="voice-announcement">
          {announcement}
        </p>
        <p className="sr-only" role="status" data-testid="voice-notice">
          {calm}
        </p>
        {(problem || calm) && <VoiceMessage text={problem || calm} error={!!problem} />}
        {waiting ? (
          waiting.shown && <JoiningBar joining={waiting} />
        ) : call ? (
          <section className="voice-dock" aria-label="Voice controls">
            {recovery && !reconnecting && (
              <div className="recovery-dock">
                <span className="voice-tile" data-off aria-hidden="true">
                  <MicOff size={20} />
                </span>
                <div className="recovery-room" role="status">
                  <strong title={recovery.name}>{channel?.name ?? recovery.name}</strong>
                  <span>
                    {server?.status.kind === 'reconnecting'
                      ? 'Reconnecting · Mic off'
                      : recovery.phase === 'waiting'
                        ? 'Rejoining voice… · Mic off'
                        : !channel?.canJoin
                          ? 'Room unavailable · Mic off'
                          : 'Voice disconnected · Mic off'}
                  </span>
                </div>
                {recovery.phase === 'rejoin' && channel?.canJoin && (
                  <button
                    className="button primary"
                    disabled={busy || server?.status.kind !== 'connected'}
                    onClick={() => void joinRoom(recovery, { audio: recovery, keepPage: true })}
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
                  <span
                    className="voice-tile"
                    data-talking={talking || undefined}
                    data-trouble={(!talking && trouble) || undefined}
                    aria-hidden="true"
                  >
                    {talking ? (
                      <AudioLines size={20} />
                    ) : trouble ? (
                      <Signal size={20} />
                    ) : (
                      <Volume2 size={20} />
                    )}
                  </span>
                  <span>
                    <strong>{room}</strong>
                    <span
                      role="status"
                      className="call-status"
                      data-tone={micOff && connected ? 'off' : 'slow'}
                      title={micOff ? mic.guidance : undefined}
                    >
                      {micOff || (slow && 'Slow connection')}
                      {talking && <span className="sr-only">Transmitting</span>}
                    </span>
                    {!micOff && !slow && (
                      <span className="call-server">{server && serverName(server)}</span>
                    )}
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
                        onSelect: () =>
                          view &&
                          openAdmin({
                            server: active.serverId,
                            selected: useAppStore.getState().selectedServerId,
                            view,
                            initial: 'invites',
                          }),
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
        ) : (
          failed && <FailedBar failed={failed} />
        )}
      </VoiceBar>
    </>
  )
}
