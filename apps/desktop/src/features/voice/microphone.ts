import { useShallow } from 'zustand/react/shallow'
import type { ChannelView } from '../../lib/generated/ChannelView'
import type { ConnectionStatus } from '../../lib/generated/ConnectionStatus'
import type { ServerView } from '../../lib/generated/ServerView'
import { isTauri } from '../../lib/tauri'
import { useAudioStore } from '../settings/audio/store'
import { useShortcuts, type Snapshot } from '../settings/shortcuts/store'
import { useVoiceStore } from './store'

export function bindingLabel(code: string) {
  return code.replace(/^(Key|Digit)([A-Z0-9])$/, '$2')
}

// A configured global shortcut owns the gate even while the listener is
// suspended or unavailable. Never silently enable a different in-app key.
function talkBinding(code: string, snapshot: Snapshot | null) {
  if (!snapshot && isTauri()) return { kind: 'loading' } as const
  if (snapshot?.preferences.ptt || snapshot?.preferences.portal) {
    if (snapshot.suspended || snapshot.capturing) return { kind: 'paused' } as const
    if (!snapshot.running) return { kind: 'unavailable' } as const
    const label = snapshot.systemBinding ? 'your system shortcut' : snapshot.labels[0]
    if (!label) return { kind: 'unavailable' } as const
    return { kind: 'global', label } as const
  }
  return code
    ? ({ kind: 'local', label: bindingLabel(code) } as const)
    : ({ kind: 'missing' } as const)
}

export function useTalkBinding(code: string) {
  return useShortcuts(useShallow(({ snapshot }) => talkBinding(code, snapshot)))
}

function status(label: string, guidance: string) {
  return { label, guidance, transmitting: false, inAppPtt: false, needsKey: false }
}

// Without a room, describe the saved talking mode before joining.
export function useMicrophoneGuidance(room?: {
  server?: string
  view?: ServerView
  channel?: ChannelView
  connection?: ConnectionStatus['kind']
  surface?: 'settings'
}) {
  const { server, view, channel, connection, surface } = room ?? {}
  const active = useVoiceStore((s) => s.active)
  const mode = useAudioStore((s) => (s.loaded ? s.preferences.mode : null))
  const inAppKey = useAudioStore((s) => s.preferences.binding)
  const binding = useTalkBinding(inAppKey)
  const speaking = useVoiceStore((s) =>
    Boolean(server && view && s.speaking[server]?.includes(view.ownUserId)),
  )
  const joined = !!active && active.serverId === server && active.channelId === channel?.id
  if (room && server) {
    if (connection === 'restoring' && joined)
      return status('Rejoining voice', 'Your microphone is off while voice reconnects.')
    if (connection === 'reconnecting' && joined)
      return status('Mic off', 'Your microphone is off while voice reconnects.')
    if (connection !== 'connected')
      return status('Offline', 'Connect to the server to use voice in this channel.')
    if (!channel || !view) return status('Status unavailable', 'Microphone status is unavailable.')
    if (joined) {
      if (!active.ready)
        return status('Rejoining voice', 'Your microphone is off while voice reconnects.')
      if (active.deafened) return status('Deafened', 'You are deafened. Others cannot hear you.')
      if (active.muted) return status('Muted', 'You are muted. Others cannot hear you.')
      if (
        view.participants.some(
          (p) => p.userId === view.ownUserId && p.channelId === channel.id && p.serverMuted,
        )
      )
        return status('Server muted', 'A moderator muted you in this channel.')
    }
    if (!channel.canSpeak) return status('Listen only', 'You can only listen in this channel.')
  }
  if (mode === 'ptt') {
    if (binding.kind === 'loading') return status('Mic off', 'Checking push-to-talk shortcuts…')
    if (binding.kind === 'missing') {
      const guidance =
        surface === 'settings'
          ? 'Choose an in-app key to speak while Sideband is focused.'
          : joined
            ? 'Your microphone is off. Set up a key to speak.'
            : 'You’ll choose a key after joining. Your microphone stays off until then.'
      return { ...status('Push-to-talk', guidance), needsKey: true }
    }
    if (binding.kind === 'unavailable')
      return status(
        'Key unavailable',
        'Your global shortcut is unavailable. Your microphone is off.',
      )
    if (binding.kind === 'paused') return status('Mic off', 'Your global shortcut is paused.')
    const hold = 'Hold ' + binding.label
    const guidance =
      joined || surface === 'settings'
        ? hold +
          (surface === 'settings' && binding.kind === 'local'
            ? ' to speak while Sideband is focused.'
            : ' to speak.')
        : 'After joining, hold ' + binding.label + ' to speak.'
    return {
      ...status(joined && speaking ? 'Transmitting' : joined ? hold : 'Push-to-talk', guidance),
      sidebar: hold + ' to speak in voice.',
      transmitting: joined && speaking,
      inAppPtt: joined && binding.kind === 'local',
    }
  }
  if (mode !== 'vad')
    return status('Mode unavailable', 'Check your talking mode in Audio settings.')
  const guidance =
    surface === 'settings'
      ? 'Your microphone transmits when it detects speech.'
      : joined
        ? 'Voice activation is listening for speech.'
        : 'After joining, your microphone will transmit when it detects speech.'
  return {
    ...status(joined && speaking ? 'Transmitting' : 'Voice activation', guidance),
    sidebar: 'After joining, your mic transmits when it detects speech.',
    transmitting: joined && speaking,
  }
}
