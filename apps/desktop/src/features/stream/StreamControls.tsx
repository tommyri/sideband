import { MonitorUp, Square } from 'lucide-react'
import { useState } from 'react'
import { useVoiceStore } from '../voice/store'
import { openViewer, useStreams, useStreamPolling } from './store'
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
  const view = useStreams((s) => s.views[server])
  const [picker, setPicker] = useState(false)
  const [error, setError] = useState('')
  const share = view?.share
  const active = share && share.state !== 'stopped'
  const allowed = connected && !!view?.canShare
  return (
    <div className="stream-controls" data-sharing={share?.state === 'sharing' || undefined}>
      {active ? (
        <>
          {share.state === 'sharing' ? (
            <LiveShare key={share.id} share={share} />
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
            onClick={() => void api.stop().catch((e) => setError(api.message(e)))}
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
    <span className="stream-live" aria-hidden="true">
      LIVE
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
        disabled={!eligible}
        aria-disabled={busy || undefined}
        aria-busy={busy || undefined}
        aria-label={`${label} ${name}’s screen${label === 'Watching' ? '. Bring viewer forward' : ''}`}
        data-watching={(eligible && watching && !busy) || undefined}
        onClick={() => void watch()}
      >
        {badge}
        {label}
      </button>
      {error && (
        <small className="stream-error" role="alert">
          {error.message}
        </small>
      )}
    </>
  )
}
