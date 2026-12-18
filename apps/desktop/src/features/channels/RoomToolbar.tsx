import { useEffect, useRef, useState } from 'react'
import { Ellipsis, ScreenShare } from 'lucide-react'
import { ActionMenu } from '../../components/ActionMenu'
import { LeaveButton, MicrophoneButtons } from '../voice/VoiceButtons'
import { openSettings } from '../settings/navigation'
import { openShareControls, useStreams } from '../stream/store'
import { useVoiceStore } from '../voice/store'

export function RoomToolbar({ server, invite }: { server: string; invite?: () => void }) {
  const controls = useRef<HTMLDivElement>(null)
  const [hidden, setHidden] = useState(false)
  const canShare = useStreams((s) => s.views[server]?.canShare)
  const sharing = useStreams((s) => {
    const share = s.views[server]?.share
    return !!share && share.server === server && share.state !== 'stopped'
  })
  const ready = useVoiceStore((s) => s.active?.ready && !s.busy)
  useEffect(() => {
    const bar = controls.current!
    const stage = bar.parentElement!
    let timer: number
    let hover = false
    const activity = () => {
      setHidden(false)
      window.clearTimeout(timer)
      if (
        hover ||
        bar.contains(document.activeElement) ||
        bar.querySelector('[aria-expanded="true"]')
      )
        return
      timer = window.setTimeout(() => setHidden(true), 3000)
    }
    const enter = () => {
      hover = true
      activity()
    }
    const leave = () => {
      hover = false
      activity()
    }
    const menu = new MutationObserver(activity)
    menu.observe(bar, { subtree: true, attributes: true, attributeFilter: ['aria-expanded'] })
    window.addEventListener('sideband-picture-activity', activity)
    stage.addEventListener('pointermove', activity)
    stage.addEventListener('pointerdown', activity)
    bar.addEventListener('pointerenter', enter)
    bar.addEventListener('pointerleave', leave)
    bar.addEventListener('focusin', activity)
    bar.addEventListener('focusout', activity)
    activity()
    return () => {
      window.clearTimeout(timer)
      menu.disconnect()
      window.removeEventListener('sideband-picture-activity', activity)
      stage.removeEventListener('pointermove', activity)
      stage.removeEventListener('pointerdown', activity)
      bar.removeEventListener('pointerenter', enter)
      bar.removeEventListener('pointerleave', leave)
      bar.removeEventListener('focusin', activity)
      bar.removeEventListener('focusout', activity)
    }
  }, [])
  return (
    <div
      className="floating-controls"
      ref={controls}
      role="group"
      aria-label="Room controls"
      data-idle={hidden || undefined}
    >
      <MicrophoneButtons />
      <button
        className="button secondary"
        aria-label={sharing ? 'Sharing controls' : 'Share screen'}
        title={sharing ? 'Sharing controls' : 'Share screen'}
        aria-pressed={sharing}
        disabled={!ready || (!sharing && !canShare)}
        onClick={() => openShareControls(server)}
      >
        <ScreenShare size={20} />
      </button>
      <ActionMenu
        className="button secondary"
        label="More voice actions"
        actions={[
          { label: 'Audio settings', onSelect: () => openSettings('audio') },
          ...(invite ? [{ label: 'Invite friends', onSelect: invite }] : []),
        ]}
      >
        <Ellipsis size={20} />
      </ActionMenu>
      <LeaveButton />
    </div>
  )
}
