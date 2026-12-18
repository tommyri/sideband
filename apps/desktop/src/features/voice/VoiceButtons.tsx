import { Headphones, HeadphoneOff, Mic, MicOff, PhoneOff } from 'lucide-react'
import { useAppStore } from '../../store/app-store'
import { leaveVoice, voiceControl } from './api'
import { useJoinAudio } from './joinAudio'
import { runVoice, useVoiceStore } from './store'

export function MicrophoneButtons() {
  const active = useVoiceStore((s) => s.active)
  const busy = useVoiceStore((s) => s.busy || !!s.recovery)
  const connected = useAppStore((s) =>
    s.servers.some(
      (server) => server.id === active?.serverId && server.status.kind === 'connected',
    ),
  )
  const prepared = useJoinAudio()
  const { muted, deafened } = active ?? prepared
  const mute = muted ? 'Unmute' : 'Mute'
  const deafen = deafened ? 'Undeafen' : 'Deafen'
  const disabled = busy || (!!active && !connected)
  return (
    <>
      <button
        className="button secondary"
        aria-pressed={muted}
        aria-label={mute}
        title={active ? mute : mute + ' on joining voice'}
        disabled={disabled || deafened}
        onClick={() =>
          active
            ? void runVoice(() => voiceControl('mute', !muted))
            : useJoinAudio.setState({ muted: !muted })
        }
      >
        {muted || deafened ? <MicOff size={20} /> : <Mic size={20} />}
      </button>
      <button
        className="button secondary"
        aria-pressed={deafened}
        aria-label={deafen}
        title={active ? deafen : deafen + ' on joining voice'}
        disabled={disabled}
        onClick={() =>
          active
            ? void runVoice(() => voiceControl('deafen', !deafened))
            : useJoinAudio.setState({ deafened: !deafened })
        }
      >
        {deafened ? <HeadphoneOff size={20} /> : <Headphones size={20} />}
      </button>
    </>
  )
}

export function LeaveButton({ label = false }: { label?: boolean }) {
  const busy = useVoiceStore((s) => s.busy)
  async function leave() {
    const { recovery } = useVoiceStore.getState()
    try {
      await leaveVoice()
    } finally {
      if (recovery && recovery === useVoiceStore.getState().recovery)
        useVoiceStore.setState({ recovery: null })
    }
  }
  return (
    <button
      className="button call-leave"
      aria-label="Leave voice"
      title="Leave voice"
      disabled={busy}
      onClick={() => void runVoice(leave)}
    >
      <PhoneOff size={20} />
      {label && 'Leave voice'}
    </button>
  )
}
