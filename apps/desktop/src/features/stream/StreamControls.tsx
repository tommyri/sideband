import { MonitorUp, Square } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { useVoiceStore } from '../voice/store'
import { replaceShare, openViewer, useStreams, useStreamPolling } from './store'
import { LiveShare } from './LiveShare'
import { SourcePicker } from './SourcePicker'
import * as api from './api'

export function StreamControls({
  server,
  channel,
  connected,
}: {
  server: string
  channel: string
  connected: boolean
}) {
  useStreamPolling(server)
  const root = useRef<HTMLDivElement>(null)
  const view = useStreams((s) => s.views[server])
  const [picker, setPicker] = useState(false)
  const [error, setError] = useState('')
  const share = view?.share
  const [switching, setSwitching] = useState<api.Share | null>(null)
  const [detailsOpen, setDetailsOpen] = useState(false)
  const [failed, setFailed] = useState<{ id: string; source: string } | null>(null)
  const pending = useRef<string | null>(null)
  function reportFailure(id: string, source: string) {
    const current = useStreams.getState().views[server]?.share
    if (current?.id !== id || current.state !== 'paused') return
    setFailed({ id, source })
    setDetailsOpen(true)
  }
  const stop = () => void api.stop().catch((e) => setError(api.message(e)))
  const paused = share?.state === 'paused'
  const running = paused || share?.state === 'sharing'
  const active = share && share.state !== 'stopped'
  const allowed = connected && !!view?.canShare
  useEffect(() => {
    function open(event: Event) {
      if (!(event instanceof CustomEvent) || event.detail !== server || picker || switching) return
      if (active) root.current?.querySelector<HTMLButtonElement>('.share-live')?.click()
      else if (allowed) setPicker(true)
    }
    window.addEventListener('sideband-share-controls', open)
    return () => window.removeEventListener('sideband-share-controls', open)
  }, [server, active, allowed, picker, switching])
  async function transition(changeSource = false) {
    if (!share || !running || pending.current === share.id || switching || picker) return
    pending.current = share.id
    setError('')
    try {
      const next = paused && changeSource ? share : await api.privacy(share.id, !paused)
      if (next.state !== 'paused' && next.state !== 'sharing') return
      if (!replaceShare(share.id, next)) return
      if (next.state === 'sharing' && share.resumePreset === next.preset)
        api.remember(server, next.preset, next.cursor)
      if (changeSource && next.state === 'paused') setSwitching(next)
    } catch (e) {
      if (paused)
        reportFailure(share.id, share.display ? share.source.split(' · ')[0]! : share.source)
      else if (useStreams.getState().views[server]?.share?.id === share.id) setError(api.message(e))
    } finally {
      if (pending.current === share.id) pending.current = null
    }
  }
  if (detailsOpen && !running) setDetailsOpen(false)
  if (failed && (!paused || failed.id !== share?.id)) setFailed(null)
  if (switching && (!paused || switching.id !== share?.id)) setSwitching(null)
  useEffect(() => {
    function toggle(event: Event) {
      if (event instanceof CustomEvent && event.detail !== share?.id) return
      if (
        document.hasFocus() &&
        document.activeElement?.closest('input,textarea,select,[contenteditable=true]')
      )
        return
      if (
        !allowed ||
        (paused && share?.reason && share.reason !== 'failed') ||
        document.querySelector('dialog[open],[data-binding-capture="true"]')
      )
        return
      void transition()
    }
    window.addEventListener('sideband-toggle-sharing', toggle)
    return () => window.removeEventListener('sideband-toggle-sharing', toggle)
  })
  return (
    <div ref={root} className="stream-controls" data-sharing={running || undefined}>
      {active ? (
        <>
          {running ? (
            <LiveShare
              share={share}
              stop={stop}
              toggle={() => void transition()}
              changeSource={() => void transition(true)}
              failedSource={failed?.source}
              open={detailsOpen}
              setOpen={setDetailsOpen}
            />
          ) : (
            <span role="status">
              {share.state === 'starting' ? 'Starting screen share…' : 'Stopping screen share…'}
            </span>
          )}
          <button
            className="button call-leave share-stop"
            aria-label="Stop sharing"
            title="Stop sharing"
            disabled={share.state === 'stopping'}
            onClick={stop}
          >
            <Square size={14} fill="currentColor" />
            <span>Stop sharing</span>
          </button>
        </>
      ) : (
        <button
          className="button secondary"
          disabled={!allowed}
          aria-label="Share screen"
          title={allowed ? 'Share screen' : 'Join voice with STREAM permission to share'}
          onClick={() => setPicker(true)}
        >
          <MonitorUp size={16} />
          <span className="share-label">Share screen</span>
        </button>
      )}
      {(error || share?.error) && <p role="alert">{error || share?.error}</p>}
      {switching && paused && allowed && (
        <SourcePicker
          server={server}
          channel={channel}
          allowed={allowed}
          previous={switching}
          failed={(source) => reportFailure(switching.id, source)}
          close={() => setSwitching((current) => (switching === current ? null : current))}
        />
      )}
      {picker && (
        <SourcePicker
          key={server}
          server={server}
          channel={channel}
          allowed={allowed}
          close={() => setPicker(false)}
        />
      )}
    </div>
  )
}
export function WatchStream({
  server,
  share,
  name,
}: {
  server: string
  share: api.Snapshot['tracks'][number]
  name: string
}) {
  const { track, user, channel } = share
  const own = useVoiceStore((s) => s.views[server]?.ownUserId === user)
  const eligible = useVoiceStore(
    (s) => s.active?.ready && s.active.serverId === server && s.active.channelId === channel,
  )
  const busy = useStreams((s) => s.opening.has(`${server}:${track}`))
  const watching = useStreams(
    (s) => s.views[server]?.watching.some((v) => v.track === track) ?? false,
  )
  const [error, setError] = useState<{ message: string; watching: boolean } | null>(null)
  // Retry from any surface and native viewer closes invalidate this row's error.
  if (error && (!eligible || busy || error.watching !== watching)) setError(null)
  const badge = (
    <span className="stream-live" data-paused={share.paused || undefined} aria-hidden="true">
      {share.paused ? 'PAUSED' : 'LIVE'}
    </span>
  )
  if (own) return badge

  const label = !eligible ? 'Join to watch' : busy ? 'Opening…' : watching ? 'Watching' : 'Watch'
  async function watch() {
    if (!eligible || busy) return
    try {
      await openViewer(server, track)
    } catch (e) {
      setError({ message: api.message(e), watching })
    }
  }
  return (
    <>
      <button
        className="stream-watch"
        title={!eligible ? 'Join to watch' : undefined}
        disabled={!eligible}
        aria-disabled={busy || undefined}
        aria-busy={busy || undefined}
        aria-label={`${label} ${name}’s screen${label === 'Watching' ? '. Bring viewer forward' : ''}`}
        data-watching={(eligible && watching && !busy) || undefined}
        onClick={() => void watch()}
      >
        {badge}
        <span className="stream-watch-label">{label}</span>
      </button>
      {error && (
        <small className="stream-error" role="alert">
          {error.message}
        </small>
      )}
    </>
  )
}
