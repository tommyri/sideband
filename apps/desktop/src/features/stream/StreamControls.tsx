import { MonitorUp, X } from 'lucide-react'
import { useState } from 'react'
import { useVoiceStore } from '../voice/store'
import { openViewer, useStreams, useStreamPolling } from './store'
import { ShareQuality } from './QualityMenu'
import { SourcePicker } from './SourcePicker'
import * as api from './api'
function LiveShare({ share }: { share: api.Share }) {
  const [changing, setChanging] = useState(false)
  const [failed, setFailed] = useState<api.Preset | null>(null)
  const [dismissed, setDismissed] = useState(false)
  const limited = share.limit === 'upload' || share.limit === 'viewers'
  if (dismissed && !limited) setDismissed(false)
  async function change(preset: api.Preset) {
    setFailed(null)
    setChanging(true)
    try {
      await api.change(share.server, preset)
      api.remember(share.server, preset, share.cursor)
      useStreams.setState(({ views }) => {
        const view = views[share.server]
        if (!view?.share || view.share.state !== 'sharing') return {}
        return {
          views: { ...views, [share.server]: { ...view, share: { ...view.share, preset } } },
        }
      })
    } catch {
      setFailed(preset)
    } finally {
      setChanging(false)
    }
  }
  const status =
    share.limit === 'upload'
      ? 'Upload limited'
      : share.limit === 'viewers'
        ? 'Viewer connection limited'
        : share.limit === 'recovering'
          ? 'Recovering quality'
          : 'Stable connection'
  return (
    <>
      <div className="share-source" role="status">
        <strong title={share.source}>
          <span className="stream-live">LIVE</span>
          {share.source}
        </strong>
        <small>{share.viewers} watching</small>
      </div>
      <div className="share-health" title={share.renditions}>
        <strong>
          {share.fps
            ? share.fps + ' FPS · ' + (share.bitrate / 1e6).toFixed(1) + ' Mb/s'
            : 'Measuring…'}
        </strong>
        <small>{changing ? 'Changing quality…' : status}</small>
      </div>
      <ShareQuality
        live
        quality={share.quality}
        value={share.preset}
        disabled={changing}
        choose={(next) => void change(next)}
      />
      {(failed || (limited && !dismissed)) && (
        <div className="share-notice" role={failed ? 'alert' : 'status'}>
          <strong>
            {failed ? 'Still sharing at ' + api.caption(share.preset) : 'Using less bandwidth'}
          </strong>
          <span>
            {failed
              ? 'The encoder couldn’t start at ' +
                (failed.split('p')[0] === share.preset.split('p')[0]
                  ? failed.split('p')[1] + ' FPS'
                  : api.caption(failed)) +
                '. Your viewers stayed connected.'
              : share.limit === 'upload'
                ? 'Your upload slowed down. Detail will return as it improves.'
                : 'Viewers are falling behind. Detail will return as their connections improve.'}
          </span>
          <button
            aria-label="Dismiss quality notice"
            onClick={() => (failed ? setFailed(null) : setDismissed(true))}
          >
            <X size={16} />
          </button>
        </div>
      )}
    </>
  )
}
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
            <LiveShare share={share} />
          ) : (
            <span role="status">
              {share.state === 'starting' ? 'Starting screen share…' : 'Stopping screen share…'}
            </span>
          )}
          <button
            className="button call-leave"
            disabled={share.state === 'stopping'}
            onClick={() => void api.stop().catch((e) => setError(api.message(e)))}
          >
            Stop sharing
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
