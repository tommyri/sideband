import { useJoinAudio } from './joinAudio'
import { record } from '../testing/report'
import { dismissHeadsetCheck } from '../settings/audio/headsetOffer'
import { invokeBridge } from '../../lib/tauri'
import type { MemberAction } from '../../lib/generated/MemberAction'
import type { ServerView } from '../../lib/generated/ServerView'
import type { DeviceRoutePayload } from '../../lib/generated/DeviceRoutePayload'

export const getServerView = (serverId: string) =>
  invokeBridge<ServerView>('get_server_view', { serverId })
export const joinVoice = (
  serverId: string,
  channelId: string,
  state = useJoinAudio.getState(),
  rejoin?: { userId: string; profileId: string },
) =>
  invokeBridge<void>('join_voice', {
    serverId,
    channelId,
    ...(rejoin && { rejoin }),
    startMuted: state.muted,
    startDeafened: state.deafened,
  }).then(dismissHeadsetCheck)
export const leaveVoice = () => invokeBridge<void>('leave_voice')
export const voiceControl = (action: 'mute' | 'deafen', enabled: boolean) => {
  record('local-voice-control', { action, enabled })
  return invokeBridge<void>('voice_control', { action, enabled })
}
export const memberAction = (input: MemberAction) => invokeBridge<void>('member_action', { input })

// The call's device indicator: empty while both streams are on the device the
// user wants. A missing device is reopened in the background.
export function deviceRouteText(capture: DeviceRoutePayload, playback: DeviceRoutePayload) {
  if (capture === 'missing' && playback === 'missing')
    return 'Audio devices disconnected. Reconnecting…'
  const text = (route: DeviceRoutePayload, device: string) =>
    route === 'missing'
      ? `${device} disconnected. Reconnecting…`
      : route === 'fallback'
        ? `${device} unavailable; using the system default.`
        : ''
  return [text(capture, 'Microphone'), text(playback, 'Audio output')].filter(Boolean).join(' ')
}
