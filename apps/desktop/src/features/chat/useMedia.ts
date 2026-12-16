import { useCallback, useEffect, useRef, useState } from 'react'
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

export function usePreviews(server: string, external?: string) {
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
          preview: external,
          autoPreview,
        })
        if (transfers.get(id) !== transfer) return
        const result: { data: string; mime: string } = external ? JSON.parse(data) : { data, mime }
        const url = mediaBlob(result.data, result.mime)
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
    [external, server, transfers, update, urls],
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
