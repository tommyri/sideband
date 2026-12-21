import { useCallback, useEffect, useRef, useState } from 'react'
import { Play } from 'lucide-react'
import { gifMedia } from './api'
import { useDisplay } from '../display/preferences'
import { useReducedMotion } from '../emoji/useEmojiSet'
import { useVisibility, useVisibleBlob } from './useMedia'
import './gifs.css'

// A long transcript can unmount a paused item while it is out of view.
// Remember only manual pauses, scoped to the account and message.
const paused = new Set<string>()
function usePlayback(start = false, identity?: string) {
  const auto = useDisplay((s) => s.autoplayGifs)
  const reduced = useReducedMotion()
  const autoplay = auto && !reduced && !(identity && paused.has(identity))
  const [choice, setChoice] = useState(() => ({
    auto,
    reduced,
    playing: start || autoplay,
  }))
  // A device preference change takes effect even for a preview already playing.
  if (choice.auto !== auto || choice.reduced !== reduced)
    setChoice({ auto, reduced, playing: autoplay })
  const toggle = () => {
    if (identity) {
      if (choice.playing) {
        if (paused.size >= 256) paused.delete(paused.values().next().value!)
        paused.add(identity)
      } else paused.delete(identity)
    }
    setChoice({ auto, reduced, playing: !choice.playing })
  }
  return { playing: choice.playing, toggle }
}

type Mode = 'message' | 'draft' | 'result' | 'preview'

export function GifMedia({
  server,
  id,
  title,
  mode = 'message',
  choose,
  start = false,
  onReady,
  identity,
}: {
  server: string
  id: string
  title?: string
  mode?: Mode
  choose?: (play: boolean) => void
  start?: boolean
  identity?: string
  onReady?: (ready: boolean) => void
}) {
  const small = mode === 'result' || mode === 'draft'
  const load = useCallback(async () => {
    const clip = await gifMedia(server, id, small)
    return clip && { data: clip.base64, mime: clip.mime, title: clip.title }
  }, [id, server, small])
  const { media, container, visible, fail, retry } = useVisibleBlob(load)
  const { playing, toggle } = usePlayback(start, identity)
  const video = useRef<HTMLVideoElement>(null)
  const label = media?.title || title || 'GIF'
  const url = media?.url
  useEffect(() => {
    const element = video.current
    if (!element || !url || !visible || !playing) return
    let live = true
    void element.play().catch(() => {
      if (live) fail()
    })
    return () => {
      live = false
      element.pause()
    }
  }, [visible, playing, url, fail])

  useEffect(() => {
    if (!url) onReady?.(false)
  }, [url, onReady])
  const picture = url ? (
    <video
      src={url}
      muted
      loop
      playsInline
      preload="auto"
      ref={video}
      onLoadedData={() => onReady?.(true)}
      onError={fail}
      aria-label={label}
    />
  ) : (
    <span role="status">Loading GIF…</span>
  )
  return (
    <div ref={container} className={`gif-media gif-${mode}`}>
      {media?.removed || media?.failed ? (
        <div role="status" className="gif-error">
          GIF unavailable
          {media.removed ? (
            <small>This GIF is no longer on Gifbox.</small>
          ) : (
            <button type="button" className="button secondary" onClick={retry}>
              Try again
            </button>
          )}
        </div>
      ) : choose ? (
        <>
          <button
            type="button"
            className="gif-result-open"
            aria-label={'Preview ' + label}
            onClick={() => choose(false)}
          >
            {picture}
          </button>
          {!playing && url && (
            <button
              type="button"
              className="gif-play"
              aria-label={'Play ' + label}
              onClick={() => choose(true)}
            >
              <Play size={18} />
            </button>
          )}
        </>
      ) : (
        <>
          {picture}
          {mode !== 'draft' && (
            <div className="gif-caption">
              <button type="button" className="button secondary" disabled={!url} onClick={toggle}>
                {playing ? 'Pause' : 'Play'}
              </button>
              <span>
                {label}
                {mode === 'message' && ' · via Gifbox'}
              </span>
            </div>
          )}
        </>
      )}
    </div>
  )
}

// Uploaded GIFs use the image gallery and its download limits. A still canvas
// replaces the animated element when motion is disabled or the tile scrolls away.
export function GifImage({
  url,
  label,
  onError,
  open,
}: {
  url: string
  label: string
  onError: () => void
  open?: () => void
}) {
  const { container, visible } = useVisibility()
  const { playing, toggle } = usePlayback()
  const canvas = useRef<HTMLCanvasElement>(null)
  const active = visible && playing
  useEffect(() => {
    const still = canvas.current
    if (!still || active) return
    const image = new Image()
    image.onload = () => {
      const scale = Math.min(1, 1600 / Math.max(image.naturalWidth, image.naturalHeight))
      still.width = Math.max(1, Math.round(image.naturalWidth * scale))
      still.height = Math.max(1, Math.round(image.naturalHeight * scale))
      still.getContext('2d')?.drawImage(image, 0, 0, still.width, still.height)
    }
    image.onerror = onError
    image.src = url
    return () => {
      image.onload = null
      image.onerror = null
    }
  }, [url, active, onError])
  const image = active ? (
    <img src={url} alt={label} onError={onError} />
  ) : (
    <canvas role="img" aria-label={label} ref={canvas} />
  )
  return (
    <div ref={container} className="gif-upload">
      {open ? (
        <button className="chat-image-button" aria-label={'Enlarge ' + label} onClick={open}>
          {image}
        </button>
      ) : (
        image
      )}
      <button className="gif-upload-toggle" type="button" onClick={toggle}>
        {playing ? 'Pause' : 'Play'}
      </button>
    </div>
  )
}
