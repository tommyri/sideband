import { Play } from 'lucide-react'
import { useLayoutEffect, useRef, useState } from 'react'
import { cancelFile, fileSize, previewLimits } from './attachments'
import { Download, type FileProps } from './FileDownload'
import { usePreviews, useVisibleMedia } from './useMedia'

// Use the first decoded local frame. Keep the poster small even for 4K input.
function poster(video: HTMLVideoElement) {
  if (!video.videoWidth || !video.videoHeight || video.poster) return
  const frame = document.createElement('canvas')
  const scale = Math.min(1, 1024 / video.videoWidth, 576 / video.videoHeight)
  frame.width = Math.max(1, Math.round(video.videoWidth * scale))
  frame.height = Math.max(1, Math.round(video.videoHeight * scale))
  const context = frame.getContext('2d')
  if (!context) return
  context.drawImage(video, 0, 0, frame.width, frame.height)
  video.poster = frame.toDataURL('image/jpeg', 0.85)
}

export function Playable({ server, file, kind }: FileProps & { kind: 'audio' | 'video' }) {
  const previews = usePreviews(server)
  const { container, automatic } = useVisibleMedia(file, previews)
  const [started, setStarted] = useState(false)
  const video = useRef<HTMLVideoElement>(null)
  const item = previews.media[file.id]
  useLayoutEffect(() => {
    const media = container.current?.querySelector<HTMLMediaElement>('audio, video')
    return () => {
      if (media && !media.paused) media.pause()
    }
  }, [container, item?.url])
  const pending = item?.loading || automatic
  const tooLarge = kind === 'video' && file.size > previewLimits.video * 1024 * 1024
  const fail = () => previews.unsupported(file.id, kind)
  const download = !item?.unavailable && <Download file={file} server={server} />
  const ready = item?.url || pending
  return (
    <div
      className={ready ? 'chat-' + kind : 'chat-media-prompt'}
      role="group"
      aria-label={file.filename}
      ref={container}
    >
      {ready ? (
        <>
          <div className="chat-media-content">
            {item?.url ? (
              kind === 'audio' ? (
                <audio controls src={item.url} aria-label={file.filename} onError={fail} />
              ) : (
                <>
                  <video
                    ref={video}
                    controls
                    playsInline
                    preload="auto"
                    src={item.url}
                    aria-label={file.filename}
                    onLoadedData={(event) => poster(event.currentTarget)}
                    onPlay={() => setStarted(true)}
                    onError={fail}
                  />
                  {!started && (
                    <button
                      aria-label={`Play ${file.filename}`}
                      onClick={() => void video.current?.play().catch(fail)}
                    >
                      <Play size={24} fill="currentColor" />
                    </button>
                  )}
                </>
              )
            ) : (
              <span role="status">Loading…</span>
            )}
          </div>
          <div className="chat-media-footer">
            <span>
              {file.filename} · {fileSize(file.size)}
            </span>
            {item?.loading ? (
              <button onClick={() => void cancelFile(item.loading!)}>Cancel</button>
            ) : (
              download
            )}
          </div>
        </>
      ) : (
        <>
          <strong>{file.filename}</strong>
          <span role="status">
            {item?.error ||
              fileSize(file.size) +
                (tooLarge
                  ? ' · Above the ' + previewLimits.video + ' MiB automatic preview limit'
                  : '')}
          </span>
          <div className="chat-media-buttons">
            {!item?.unavailable && !item?.unsupported && (
              <button onClick={() => void previews.load(file)}>Load {kind}</button>
            )}
            {download}
          </div>
        </>
      )}
    </div>
  )
}
