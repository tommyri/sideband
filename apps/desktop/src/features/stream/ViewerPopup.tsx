import { useEffect, useRef, useState } from 'react'
import { Maximize, Minimize, X } from 'lucide-react'
import {
  control,
  message,
  popupPlayback,
  type Sound,
  type ViewerAction,
  type ViewerPlayback,
} from './api'
import { useVideoLayout } from './useVideoLayout'
// These load with the room and Settings in the main window.
import '../channels/participant-avatar.css'
import '../settings/settings-switch.css'
import './viewer.css'
import { ShareVolume } from './ShareVolume'
import { Tool, Video } from './ViewerParts'

// A detached player has no access to the main window's server snapshots.
// Read only its own playback state and mix. Discard polls overtaken by edits.
function usePopupPlayback(label: string, fail: (message: string) => void) {
  const [playback, setPlayback] = useState<ViewerPlayback | null>(null)
  const revision = useRef(0)
  useEffect(() => {
    let stopped = false
    let timer: ReturnType<typeof setTimeout>
    async function poll() {
      const current = revision.current
      try {
        const next = await popupPlayback(label)
        if (stopped) return
        if (current === revision.current || next.state === 'private') setPlayback(next)
        timer = setTimeout(() => void poll(), 500)
      } catch (e) {
        if (!stopped) fail(message(e))
      }
    }
    void poll()
    return () => {
      stopped = true
      clearTimeout(timer)
    }
  }, [fail, label])
  function changed(sound: Sound | null) {
    revision.current++
    setPlayback((current) =>
      current && current.state !== 'private' ? { ...current, sound } : current,
    )
  }
  return { playback, changed }
}

export function ViewerPopup({ label }: { label: string }) {
  const [title, setTitle] = useState('')
  const slot = useRef<HTMLDivElement>(null)
  const [error, setError] = useState('')
  const [full, setFull] = useState(false)
  const ref = useVideoLayout([label], setError)
  const { playback, changed } = usePopupPlayback(label, setError)
  const name = title.replace(/’s screen$/, '') || 'Member'
  useEffect(() => {
    void control(label, 'title')
      .then(setTitle)
      .catch((e) => setError(message(e)))
  }, [label])
  async function run(action: ViewerAction) {
    try {
      await control(label, action)
      if (action === 'fullscreen' || action === 'exitFullscreen') setFull(action === 'fullscreen')
    } catch (e) {
      setError(message(e))
    }
  }
  useEffect(() => {
    if (!full) return
    const exit = (e: KeyboardEvent) => {
      if (e.key === 'Escape') void run('exitFullscreen')
    }
    window.addEventListener('keydown', exit)
    return () => window.removeEventListener('keydown', exit)
  })
  return (
    <div className="viewer-popup" ref={ref}>
      <div className="viewer-controls">
        <strong>{title}</strong>
        <div className="viewer-tools">
          {playback?.sound && playback.state !== 'private' && (
            <ShareVolume
              label={label}
              name={name}
              sound={playback.sound}
              changed={changed}
              fail={setError}
              slot={slot}
            />
          )}
          <button type="button" className="viewer-return" onClick={() => void run('return')}>
            Return to room
          </button>
          <Tool
            label={full ? 'Exit fullscreen' : 'Fullscreen'}
            action={() => void run(full ? 'exitFullscreen' : 'fullscreen')}
          >
            {full ? <Minimize /> : <Maximize />}
          </Tool>
          <Tool label="Stop watching" kind="stop" action={() => void run('stop')}>
            <X />
          </Tool>
        </div>
      </div>
      {error && <p role="alert">{error}</p>}
      {playback && <Video picture={{ ...playback, label, name }} />}
      <div className="viewer-mix-slot" ref={slot} />
    </div>
  )
}
