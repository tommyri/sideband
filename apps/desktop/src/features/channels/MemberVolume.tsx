import type { ActiveVoiceView } from '../../lib/generated/ActiveVoiceView'
import type { MemberView } from '../../lib/generated/MemberView'
import { memberAction } from '../voice/api'
import { runVoice } from '../voice/store'
import { useMemberVolume } from '../voice/useMemberVolume'

type Props = {
  call: ActiveVoiceView | null
  member: MemberView
  busy: boolean
  connected: boolean
}

export function MemberVolume({ call, member, busy, connected }: Props) {
  const level = useMemberVolume(call, member)
  const disabled = busy || !call?.ready
  const name = member.displayName || member.username
  const unavailable = !connected || (call && !call.ready)
  const hint = () => {
    if (unavailable) return 'Disconnected. Rejoin voice to adjust the volume.'

    if (!call) return 'Join voice on this server to adjust the volume.'
    if (member.localMuted) return `${name} is muted for you. Volume is set to ${level.value}%.`
    if (level.status === 'adjusting') return `Adjusting ${name}’s voice for you only.`
    if (level.status === 'saved')
      return level.value === 100
        ? `${name}’s volume is back at 100%.`
        : `${name}’s voice is at ${level.value}% for you.`
    return 'Only you hear this change.'
  }
  return (
    <section className="member-volume" aria-label="Local playback">
      <div className="member-volume-value">
        Playback volume <strong>{level.value}%</strong>
      </div>
      <input
        {...level.slider}
        aria-label="Playback volume"
        disabled={disabled}
        style={{ '--level': `${level.value / 2}%` } as React.CSSProperties}
      />
      <div aria-hidden="true" className="member-volume-scale">
        <span>0%</span>
        <span>100%</span>
        <span>200%</span>
      </div>
      <p role={level.error || unavailable ? 'alert' : undefined}>{level.error ?? hint()}</p>
      <div className="field-row">
        <button
          className="button secondary"
          disabled={disabled || level.value === 100}
          onClick={level.reset}
        >
          Reset to 100%
        </button>
        <button
          className="button secondary"
          disabled={disabled}
          aria-pressed={member.localMuted}
          onClick={() =>
            call &&
            void runVoice(
              async () => {
                await level.save()
                await memberAction({
                  serverId: call.serverId,
                  playbackSession: call.playbackSession,
                  userId: member.id,
                  action: 'localMute',
                  enabled: !member.localMuted,
                  channelId: null,
                  volume: null,
                  reason: null,
                })
              },
              `Couldn’t ${member.localMuted ? 'unmute' : 'mute'} ${name} for you`,
            )
          }
        >
          {member.localMuted ? 'Unmute for me' : 'Mute for me'}
        </button>
      </div>
    </section>
  )
}
