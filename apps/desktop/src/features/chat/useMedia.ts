import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from 'react'
import type { BridgeAttachment } from '../../lib/generated/BridgeAttachment'
import { useDisplay } from '../display/preferences'
import { errorText } from './api'
import {
  autoKind,
  cancelFile,
  errorCode,
  mediaBlob,
  transferFile,
  type AutoPreview,
} from './attachments'

// Leave capacity for explicit downloads and uploads. A queued thumbnail that
// scrolls out of the virtual transcript never starts a transfer.
const queued = new Set<() => Promise<void>>()
let active = 0
function pump() {
  while (active < 3 && queued.size) {
    const next = queued.values().next().value!
    queued.delete(next)
    active++
    void next().finally(() => {
      active--
      pump()
    })
  }
}

type Media = {
  url?: string
  loading?: string
  error?: string
  unavailable?: boolean
  unsupported?: boolean
}

export function usePreviews(server: string) {
  const [media, setMedia] = useState<Record<string, Media>>({})
  const [transfers] = useState(() => new Map<string, string>())
  const [urls] = useState(() => new Map<string, string>())
  const update = useCallback((id: string, value: Media) => {
    setMedia((old) => ({ ...old, [id]: value }))
  }, [])
  const release = useCallback(
    (id: string) => {
      const transfer = transfers.get(id)
      if (transfer) void cancelFile(transfer)
      transfers.delete(id)
      const url = urls.get(id)
      if (url) URL.revokeObjectURL(url)
      urls.delete(id)
    },
    [transfers, urls],
  )

  const load = useCallback(
    async (file: BridgeAttachment, autoPreview?: AutoPreview) => {
      const { id, filename, mime } = file
      if (transfers.has(id) || urls.has(id)) return
      const transfer = crypto.randomUUID()
      transfers.set(id, transfer)
      update(id, { loading: transfer })
      try {
        const data = await transferFile({
          transfer,
          server,
          attachment: id,
          filename,
          save: false,
          autoPreview,
        })
        if (transfers.get(id) !== transfer) return
        const url = mediaBlob(data, mime)
        urls.set(id, url)
        update(id, { url })
      } catch (err) {
        if (transfers.get(id) !== transfer) return
        const code = errorCode(err)
        update(id, {
          error: errorText(err),
          unavailable: code === 'attachment_unavailable' || code === 'attachment_forbidden',
          unsupported: code === 'attachment_too_large' && !autoPreview,
        })
      } finally {
        if (transfers.get(id) === transfer) transfers.delete(id)
      }
    },
    [server, transfers, update, urls],
  )

  function unsupported(id: string, kind: string) {
    release(id)
    update(id, {
      unsupported: true,
      error:
        kind === 'image'
          ? 'This image can’t be displayed.'
          : `This ${kind} can’t play on this device.`,
    })
  }
  return { media, load, unsupported, release }
}

export type Previews = ReturnType<typeof usePreviews>

export function useVisibleMedia(
  file: BridgeAttachment,
  { media, load, release }: Previews,
  ownsPreview = true,
) {
  const container = useRef<HTMLDivElement>(null)
  // The viewer borrows the grid tile's preview. Only the owner releases it
  // when that file leaves the message, keeping sibling previews intact.
  useEffect(() => {
    if (ownsPreview) return () => release(file.id)
  }, [file.id, ownsPreview, release])
  const auto = useDisplay((s) => s.autoMedia)
  const kind =
    auto && !media[file.id] && typeof IntersectionObserver !== 'undefined' ? autoKind(file) : null
  useEffect(() => {
    if (!kind || !container.current) return
    let disposed = false
    const start = () => load(file, kind)
    const observer = new IntersectionObserver(([entry]) => {
      if (disposed) return
      if (entry?.isIntersecting) {
        queued.add(start)
        pump()
      } else queued.delete(start)
    })
    observer.observe(container.current)
    return () => {
      disposed = true
      queued.delete(start)
      observer.disconnect()
    }
  }, [kind, file, load])
  return { container, automatic: !!kind }
}

function watchVisibility(notify: () => void) {
  document.addEventListener('visibilitychange', notify)
  return () => document.removeEventListener('visibilitychange', notify)
}
const foreground = () => !document.hidden

export function useVisibility() {
  const container = useRef<HTMLDivElement>(null)
  const [visible, setVisible] = useState(typeof IntersectionObserver === 'undefined')
  useEffect(() => {
    if (!container.current || typeof IntersectionObserver === 'undefined') return
    const observer = new IntersectionObserver(([entry]) => setVisible(!!entry?.isIntersecting))
    observer.observe(container.current)
    return () => observer.disconnect()
  }, [])
  const shown = useSyncExternalStore(watchVisibility, foreground)
  return { container, visible: visible && shown }
}

type BlobData = { data: string; mime: string; title?: string }

// Keep an already loaded item when it scrolls away. The virtual row owns the
// URL and cancels outstanding work on removal, preference changes or retry.
export function useVisibleBlob(load: (signal: AbortSignal) => Promise<BlobData | null>) {
  const { container, visible } = useVisibility()
  const [media, setMedia] = useState<{
    url?: string
    mime?: string
    title?: string
    failed?: boolean
    removed?: boolean
  }>()
  const [attempt, retry] = useState(0)
  const dispose = useRef<(() => void) | null>(null)
  useEffect(() => {
    return () => {
      dispose.current?.()
      dispose.current = null
    }
  }, [load, attempt])
  useEffect(() => {
    if (!visible || dispose.current || media) return
    const start = async () => {
      const controller = new AbortController()
      const { signal } = controller
      dispose.current = () => controller.abort()
      try {
        const item = await load(signal)
        if (signal.aborted) return
        dispose.current = null
        if (!item) {
          setMedia({ removed: true })
          return
        }
        const url = mediaBlob(item.data, item.mime)
        dispose.current = () => URL.revokeObjectURL(url)
        setMedia({ url, mime: item.mime, title: item.title })
      } catch {
        if (!signal.aborted) {
          dispose.current = null
          setMedia({ failed: true })
        }
      }
    }
    queued.add(start)
    pump()
    return () => {
      queued.delete(start)
    }
  }, [visible, load, attempt, media])
  const fail = useCallback(() => setMedia({ failed: true }), [])
  return {
    media,
    container,
    visible,
    fail,
    retry: () => {
      setMedia(undefined)
      retry((n) => n + 1)
    },
  }
}
