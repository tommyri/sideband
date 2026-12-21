import { useLayoutEffect, useRef, useEffectEvent } from 'react'
import { position, message, type VideoBounds } from './api'

const overlays = [
  'dialog[open]:not(.viewer-full)',
  '[role="dialog"]',
  '[role="menu"]',
  '[role="listbox"]',
  '.toast',
  '.viewer-notice',
  '.room-preview',
  '.share-notice',
  '.emoji-picker',
  '.reaction-picker-anchor',
  '[popover]:popover-open',
].join(',')

function clipped(node: Element, strip: Element) {
  const area = strip.getBoundingClientRect()
  const tile = node.getBoundingClientRect()
  return tile.top < area.top || tile.bottom > area.bottom
}

function visible(node: HTMLElement, masks: DOMRect[]): VideoBounds | null {
  const { left, top, right, bottom } = node.getBoundingClientRect()
  if (
    document.hidden ||
    left < 0 ||
    top < 0 ||
    right > innerWidth ||
    bottom > innerHeight ||
    right <= left ||
    bottom <= top ||
    masks.some(
      (rect) => rect.left < right && rect.top < bottom && rect.right > left && rect.bottom > top,
    )
  )
    return null
  // Native pictures cannot rely on CSS overflow or z-index for clipping.
  // Sample inside the tile’s rounded lower corners.
  const inset = Math.min(16, (right - left) / 2)
  for (const x of [left + inset, right - inset])
    for (const y of [top + 1, bottom - 1]) {
      if (!node.contains(document.elementFromPoint(x, y))) return null
    }
  return {
    left: left / innerWidth,
    top: top / innerHeight,
    right: right / innerWidth,
    bottom: bottom / innerHeight,
  }
}

// Keep the movable area between the conversation header and the live composer,
// including reply, upload and multiline editor height changes.
function miniBounds(root: HTMLElement) {
  const parent = root.closest('.text-workspace')
  if (!parent || !root.classList.contains('viewer-float')) return
  const bounds = parent.getBoundingClientRect()
  const top =
    parent.querySelector('.conversation-toolbar')?.getBoundingClientRect().bottom ?? bounds.top
  const bottom =
    parent.querySelector('.chat-composer')?.getBoundingClientRect().top ?? bounds.bottom
  const inset = top - bounds.top + 14 + 'px 20px ' + (bounds.bottom - bottom + 16) + 'px'
  if (root.style.inset !== inset) root.style.inset = inset
}

/** Only placement crosses IPC. No frame data is exposed to the webview. */
export function useVideoLayout(labels: string[], report: (message: string) => void) {
  const ref = useRef<HTMLDivElement>(null)
  const active = useRef(new Set<string>())
  const failure = useEffectEvent(report)
  const key = labels.join(' ')
  useLayoutEffect(() => {
    const root = ref.current
    if (!root || !key) return
    const tracks = key.split(' ')
    const mounted = active.current
    for (const label of tracks) mounted.add(label)
    const previous = new Map<string, string>()
    let live = true
    let composer: Element | null = null
    const pictures = new Map<string, HTMLElement>()
    const resize = new ResizeObserver(sync)
    function sync() {
      if (!root || !live) return
      const editor = root.closest('.text-workspace')?.querySelector('.chat-composer') ?? null
      if (editor !== composer) {
        if (composer) resize.unobserve(composer)
        if (editor) resize.observe(editor)
        composer = editor
      }
      miniBounds(root)
      const masks = Array.from(document.querySelectorAll(overlays), (el) =>
        el.getBoundingClientRect(),
      )
      for (const label of tracks) {
        const node = root.querySelector<HTMLElement>('[data-picture="' + CSS.escape(label) + '"]')
        const prior = pictures.get(label)
        if (prior !== node) {
          if (prior) resize.unobserve(prior)
          if (node) {
            resize.observe(node)
            pictures.set(label, node)
          } else pictures.delete(label)
        }
        const strip = node?.closest('.viewer-strip')
        const tile = !!strip || !!node?.closest('.viewer-grid:not([data-count="1"])')
        // A menu masks a native surface temporarily. Only a hidden player
        // or a scrolled-out thumbnail should release its delivery.
        const pause = document.hidden || !node || (!!strip && clipped(node, strip))
        const rect = !pause && !node.hasAttribute('data-waiting') ? visible(node, masks) : null
        const layout = JSON.stringify([rect, pause, tile])
        if (previous.get(label) === layout) continue
        previous.set(label, layout)
        void position(label, rect, pause, tile).catch((error) => {
          if (live && previous.get(label) === layout) {
            previous.delete(label)
            failure(message(error))
          }
        })
      }
    }
    let frame = 0
    const schedule = () => {
      if (!frame)
        frame = requestAnimationFrame(() => {
          frame = 0
          sync()
        })
    }
    resize.observe(root)
    // Modal/menu insertion has to invalidate a native picture before paint.
    const changes = new MutationObserver((records) => {
      if (records.some((r) => r.type === 'childList' || r.attributeName === 'open')) sync()
      else schedule()
    })
    changes.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: [
        'class',
        'style',
        'open',
        'hidden',
        'data-waiting',
        'data-left',
        'data-top',
        'data-picture',
        'data-count',
      ],
    })
    window.addEventListener('resize', sync)
    document.addEventListener('scroll', schedule, true)
    document.addEventListener('visibilitychange', sync)
    sync()
    return () => {
      live = false
      changes.disconnect()
      resize.disconnect()
      cancelAnimationFrame(frame)
      window.removeEventListener('resize', sync)
      document.removeEventListener('scroll', schedule, true)
      document.removeEventListener('visibilitychange', sync)
      // The stage can outlive one of its native pictures. Let the next
      // layout reclaim surviving labels before hiding the removed ones.
      for (const label of tracks) mounted.delete(label)
      queueMicrotask(() => {
        for (const label of tracks) {
          if (!mounted.has(label)) void position(label, null, true, false).catch(() => {})
        }
      })
    }
  }, [key])
  return ref
}
