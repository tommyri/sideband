import { Pause, Play, ChevronDown, Volume2, VolumeX, X } from 'lucide-react'
import { useCallback, useLayoutEffect, useRef, useState } from 'react'
import { ShareQuality } from './QualityMenu'
import { updateShare } from './store'
import * as api from './api'
import './live-share.css'

function resolution(preset: api.Preset) {
  return preset.split('p')[0] + 'p'
}

function liveMetrics(share: api.Share) {
  if (share.viewers === 0) return 'Idle'
  if (!share.fps) return 'Measuring…'
  return share.fps + ' FPS · ' + Number((share.bitrate / 1e6).toFixed(1)) + ' Mb/s'
}

function qualityFailure(requested: api.Preset, current: api.Preset) {
  const describe =
    resolution(requested) === resolution(current)
      ? (preset: api.Preset) => preset.split('p')[1] + ' FPS'
      : resolution
  return (
    'Couldn’t switch to ' +
    describe(requested) +
    '. You’re still sharing at ' +
    describe(current) +
    '.'
  )
}

function soundWarning(share: api.Share) {
  switch (share.sound) {
    case 'denied':
      return [
        share.display ? 'Computer audio wasn’t allowed' : share.source + ' sound wasn’t allowed',
        'Allow access in macOS, then start a new share.',
      ]
    case 'lost':
      return [
        share.display
          ? 'Sound stopped to keep Sideband out of your share'
          : 'Couldn’t capture ' + share.source + '’s sound',
        'Start a new share to try again with sound.',
      ]
    case 'restricted':
      return [
        'You can’t share sound right now',
        'Start a new share when you can speak in this room.',
      ]
  }
}

export function LiveShare({
  share,
  toggle,
  stop,
  changeSource,
  failedSource,
  open,
  setOpen,
}: {
  share: api.Share
  toggle: () => void
  stop: () => void
  changeSource: () => void
  failedSource?: string
  open: boolean
  setOpen: (open: boolean) => void
}) {
  const paused = share.state === 'paused'
  const minimized = share.reason === 'minimized'
  const autoResume = minimized && share.pauseOrigin === 'minimized'
  const unavailable = !!(share.reason && share.reason !== 'failed')
  const canQueueQuality = minimized || (!unavailable && !!share.resumePreset)
  const title = share.display ? share.source.split(' · ')[0] : share.source
  const action = paused ? 'Resume' : 'Pause'
  const notice = minimized
    ? title +
      (autoResume
        ? ' is minimized. Sharing resumes when you restore it.'
        : ' is minimized. Restore it, then select Resume.')
    : share.reason === 'closed'
      ? title + ' closed. Choose another source to resume.'
      : share.reason === 'access'
        ? 'Screen recording access was lost. Check permissions before sharing.'
        : failedSource
          ? failedSource + ' couldn’t start. ' + title + ' is still paused.'
          : share.reason === 'failed'
            ? 'Couldn’t resume. ' + title + ' is still paused.'
            : ''
  function changePicker() {
    close()
    changeSource()
  }
  const [stopping, setStopping] = useState(false)
  const [soundDismissed, setSoundDismissed] = useState(false)
  const [soundError, setSoundError] = useState('')
  const trigger = useRef<HTMLButtonElement>(null)
  const panel = useRef<HTMLDivElement>(null)
  const notices = useRef<HTMLDivElement>(null)
  const audible = !paused && share.sound === 'on'
  const scope = share.display ? 'Computer audio' : share.source
  const warning = soundDismissed ? null : soundWarning(share)
  const stopTitle =
    paused && share.resumeSound
      ? 'Sound paused'
      : audible
        ? 'Stop sharing ' + (share.display ? 'computer audio' : share.source + ' sound')
        : 'Sound off'
  const close = useCallback(() => {
    setOpen(false)
    trigger.current?.focus({ preventScroll: true })
  }, [setOpen])
  useLayoutEffect(() => {
    const button = trigger.current
    const details = panel.current
    if (!open || !button || !details) return
    const outside = (event: Event) => {
      if (
        event.target instanceof Node &&
        !notices.current?.contains(event.target) &&
        !details.contains(event.target) &&
        !button.contains(event.target)
      )
        setOpen(false)
    }
    // A repeated Enter from confirming the picker must never resume capture.
    const initial = paused ? details : details.querySelector('button')
    initial?.focus({ preventScroll: true })
    document.addEventListener('pointerdown', outside, true)
    document.addEventListener('focusin', outside, true)
    return () => {
      document.removeEventListener('pointerdown', outside, true)
      document.removeEventListener('focusin', outside, true)
    }
  }, [open, paused, unavailable, setOpen])
  // Reveal a new capture failure even when the quality chooser covers the notice.
  useLayoutEffect(() => {
    if (panel.current && share.sound !== 'on' && share.sound !== 'off') close()
  }, [share.sound, close])
  async function stopSound() {
    if (!audible || stopping) return
    setStopping(true)
    setSoundError('')
    try {
      await api.stopSound(share.id)
      updateShare(share, { sound: 'off' })
      trigger.current?.focus({ preventScroll: true })
    } catch (e) {
      setSoundError(api.message(e))
    } finally {
      setStopping(false)
    }
  }
  const [request, setRequest] = useState<{ id: string; failed?: api.Preset } | null>(null)
  const current = request?.id === share.id ? request : null
  const failed = current?.failed
  const failure = failed && qualityFailure(failed, share.preset)
  const changing = !!current && !failed
  const [dismissed, setDismissed] = useState(false)
  const limited = share.limit === 'upload' || share.limit === 'viewers'
  if (dismissed && !limited) setDismissed(false)
  async function change(preset: api.Preset) {
    const pending = { id: share.id }
    setRequest(pending)
    try {
      await api.change(share.server, share.id, preset)
      if (paused) updateShare(share, { resumePreset: preset })
      else if (updateShare(share, { preset })) api.remember(share.server, preset, share.cursor)
      setRequest((last) => (last === pending ? null : last))
    } catch {
      setRequest((last) => (last === pending ? { id: share.id, failed: preset } : last))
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
      <button
        className="button secondary share-live"
        type="button"
        aria-label={'Share details for ' + share.source + (paused ? ', paused' : '')}
        title={share.source}
        ref={trigger}
        aria-expanded={open}
        aria-haspopup="dialog"
        onClick={() => setOpen(!open)}
      >
        <span className="stream-live" data-paused={paused || undefined}>
          {paused ? 'PAUSED' : 'LIVE'}
        </span>
        <span>{share.display ? share.source.split(' · ')[0] : share.source}</span>
        <ChevronDown size={16} />
      </button>
      {open && (
        <div
          className="share-details"
          data-live={!paused || undefined}
          role="dialog"
          aria-label={paused ? 'Sharing paused' : 'Share details'}
          tabIndex={-1}
          ref={panel}
          onKeyDown={(e) => {
            if (e.key === 'Escape') {
              e.preventDefault()
              e.stopPropagation()
              close()
            }
          }}
        >
          {paused ? (
            <>
              <strong className="recovery-title" role="status">
                {minimized
                  ? title + ' is minimized'
                  : unavailable
                    ? title + ' is unavailable'
                    : failedSource
                      ? failedSource + ' couldn’t start'
                      : title + ' is paused'}
              </strong>
              <p>
                {autoResume
                  ? (share.resumeSound ? 'Picture and sound resume' : 'Sharing resumes') +
                    ' when you restore this window.'
                  : 'Picture and sound are paused. ' +
                    (minimized
                      ? 'Restore the window, then select Resume.'
                      : unavailable
                        ? 'Choose another source or stop sharing.'
                        : 'You’re still connected to voice.')}
              </p>
              {canQueueQuality ? (
                <div className="resume-quality">
                  Quality on resume
                  <ShareQuality
                    quality={share.quality}
                    value={share.resumePreset ?? share.preset}
                    disabled={changing}
                    choose={(next) => void change(next)}
                  />
                </div>
              ) : (
                !unavailable && (
                  <p className="recovery-quality">Quality can be changed after you resume.</p>
                )
              )}
              {canQueueQuality && failed && (
                <div className="quality-failure" role="alert">
                  Couldn’t set quality for resume. Try again.
                </div>
              )}
              <div className="recovery-actions" data-unavailable={unavailable || undefined}>
                {!unavailable && (
                  <button
                    type="button"
                    className="button primary"
                    aria-description={
                      share.resumeSound
                        ? 'Resume with ' + scope + (share.display ? '.' : ' sound.')
                        : 'Sound off'
                    }
                    onClick={() => {
                      close()
                      toggle()
                    }}
                  >
                    Resume <span>{title}</span>
                  </button>
                )}
                <button
                  type="button"
                  className={unavailable ? 'button primary' : 'button secondary'}
                  onClick={changePicker}
                >
                  Choose another source
                </button>
                <button type="button" className="button secondary" onClick={stop}>
                  Stop sharing
                </button>
              </div>
            </>
          ) : (
            <>
              <div className="share-details-heading">
                <strong title={share.source}>{title}</strong>
                <small role="status">LIVE · {share.viewers} watching</small>
              </div>
              <div className="share-health" title={status}>
                <span>{resolution(share.preset)}</span>
                <span>{liveMetrics(share)}</span>
                <span title={audible ? scope : undefined}>{audible ? scope : 'Sound off'}</span>
              </div>
              {share.limit && !failure && (
                <div className="share-limit" role="status">
                  {status}
                </div>
              )}
              {failure && (
                <div className="quality-failure" role="alert">
                  {failure}
                </div>
              )}
              <div className="share-actions">
                <ShareQuality
                  live
                  quality={share.quality}
                  value={share.preset}
                  disabled={changing}
                  choose={(next) => void change(next)}
                />
                <button
                  type="button"
                  className="button secondary"
                  disabled={changing}
                  onClick={changePicker}
                >
                  Change source
                </button>
                <button type="button" className="button secondary" onClick={stop}>
                  Stop sharing
                </button>
              </div>
            </>
          )}
        </div>
      )}
      <button
        type="button"
        onKeyDown={(e) => {
          if (e.repeat && (e.key === 'Enter' || e.key === ' ')) e.preventDefault()
        }}
        aria-label={action}
        title={unavailable ? notice : action}
        disabled={unavailable}
        className="button secondary share-pause"
        data-paused={paused || undefined}
        onClick={() => {
          if (open) setOpen(false)
          toggle()
        }}
      >
        {paused ? <Play size={16} fill="currentColor" /> : <Pause size={16} fill="currentColor" />}
        <span>{action}</span>
      </button>
      <button
        type="button"
        className="button share-audio"
        title={stopTitle}
        disabled={!audible}
        aria-disabled={stopping || undefined}
        onClick={() => void stopSound()}
        aria-label={audible ? 'Stop sound' : stopTitle}
      >
        {audible ? <Volume2 size={20} /> : <VolumeX size={20} />}
        <span>{audible ? 'Stop sound' : stopTitle}</span>
      </button>
      <div className="share-notices" ref={notices}>
        {paused && notice && !open && (
          <div className="share-unavailable" role="status">
            <Pause size={16} fill="currentColor" />
            <span>{notice}</span>
            <button type="button" className="button secondary" onClick={changePicker}>
              Change source
            </button>
          </div>
        )}
        {!paused && (warning || soundError) && (
          <div className="share-notice" role="alert">
            <strong>{soundError || warning?.[0]}</strong>
            {!soundError && <span>Video is still live. {warning?.[1]}</span>}
            <button
              type="button"
              aria-label="Dismiss sound notice"
              onClick={() => {
                if (soundError) setSoundError('')
                else setSoundDismissed(true)
                close()
              }}
            >
              <X size={16} />
            </button>
          </div>
        )}
        {!paused && !open && (failure || (limited && !dismissed)) && (
          <div className="share-notice" role={failure ? 'alert' : 'status'}>
            <strong>{failure || 'Using less bandwidth'}</strong>
            {!failure && (
              <span>
                {share.limit === 'upload'
                  ? 'Your upload slowed down. Detail will return as it improves.'
                  : 'Viewers are falling behind. Detail will return as their connections improve.'}
              </span>
            )}
            <button
              aria-label="Dismiss quality notice"
              onClick={() => {
                if (failure) setRequest(null)
                else setDismissed(true)
                trigger.current?.focus()
              }}
            >
              <X size={16} />
            </button>
          </div>
        )}
      </div>
    </>
  )
}
