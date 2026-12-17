import { Pause, Play, ChevronDown, Volume2, VolumeX, X } from 'lucide-react'
import { useLayoutEffect, useRef, useState } from 'react'
import { ShareQuality } from './QualityMenu'
import { updateShare } from './store'
import * as api from './api'
import './live-share.css'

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
  changeSource,
  failedSource,
}: {
  share: api.Share
  toggle: () => void
  changeSource: () => void
  failedSource: string
}) {
  const paused = share.state === 'paused'
  const unavailable = !!(share.reason && share.reason !== 'failed')
  const title = share.display ? share.source.split(' · ')[0] : share.source
  const action = paused ? 'Resume' : 'Pause'
  const notice =
    share.reason === 'minimized'
      ? title + ' is minimized. Restore its window to resume.'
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
  const [open, setOpen] = useState(false)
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
  function close() {
    setOpen(false)
    trigger.current?.focus({ preventScroll: true })
  }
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
    details.querySelector('button')?.focus({ preventScroll: true })
    document.addEventListener('pointerdown', outside, true)
    document.addEventListener('focusin', outside, true)
    return () => {
      document.removeEventListener('pointerdown', outside, true)
      document.removeEventListener('focusin', outside, true)
    }
  }, [open])
  // Reveal a new capture failure even when the quality chooser covers the notice.
  useLayoutEffect(() => {
    if (panel.current && share.sound !== 'on' && share.sound !== 'off') close()
  }, [share.sound])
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
      updateShare(share, { preset })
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
          role="dialog"
          aria-label="Share details"
          ref={panel}
          onKeyDown={(e) => {
            if (e.key === 'Escape') {
              e.preventDefault()
              e.stopPropagation()
              close()
            }
          }}
        >
          <div className="share-details-heading">
            <strong title={share.source}>{share.source}</strong>
            <small role="status">{share.viewers} watching</small>
            <button aria-label="Close share details" type="button" onClick={close}>
              <X size={18} />
            </button>
          </div>
          {paused ? (
            <>
              <p>
                Your picture and shared sound are paused.
                <br />
                You’re still in voice.
              </p>
              <div className="share-details-settings">
                <span>Sound on resume</span>
                <strong>{share.resumeSound ? scope : 'Off'}</strong>
              </div>
            </>
          ) : (
            <>
              <div className="share-details-settings">
                <span>Sound</span>
                <strong title={audible ? scope : undefined} data-on={audible || undefined}>
                  {audible ? scope : 'Off'}
                </strong>
                <span>Quality</span>
                <ShareQuality
                  live
                  quality={share.quality}
                  value={share.preset}
                  disabled={changing}
                  choose={(next) => void change(next)}
                />
              </div>
              <div className="share-health" title={share.renditions}>
                <span>
                  {share.fps
                    ? share.fps + ' FPS · ' + (share.bitrate / 1e6).toFixed(1) + ' Mb/s'
                    : 'Measuring…'}
                </span>
                <span>{changing ? 'Changing quality…' : status}</span>
              </div>
            </>
          )}
          <div className="change-source">
            <button type="button" className="button secondary" onClick={changePicker}>
              Change source
            </button>
          </div>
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
          setOpen(false)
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
        {!paused && (failed || (limited && !dismissed)) && (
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
              onClick={() => {
                if (failed) setFailed(null)
                else setDismissed(true)
                if (open)
                  panel.current?.querySelector<HTMLButtonElement>('.quality-toggle')?.focus()
                else trigger.current?.focus()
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
