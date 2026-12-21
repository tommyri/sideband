import { useEffect } from 'react'
import { flushSync } from 'react-dom'
import { create } from 'zustand'
import { useVoiceStore } from '../voice/store'
import { isTauri } from '../../lib/tauri'
import { remember, snapshot, start, watch, type Share, type Snapshot, type Watching } from './api'

export const useStreams = create<{
  views: Record<string, Snapshot>
  broadcasting: boolean
  opening: ReadonlySet<string>
  request?: { server: string; track: number; focus: boolean; sequence: number }
  failure?: { label: string; message: string }
  retry?: { server: string; track: number }
}>(() => ({ views: {}, broadcasting: false, opening: new Set() }))

export function hasRoomViewer(view: Snapshot | undefined, channel: string) {
  return !!view?.watching.some(
    (p) => !p.popped && view.tracks.some((t) => t.track === p.track && t.channel === channel),
  )
}

export function openShareControls(server: string) {
  window.dispatchEvent(new CustomEvent('sideband-share-controls', { detail: server }))
}

export const isBroadcasting = (s: ReturnType<typeof useStreams.getState>) => s.broadcasting

// The native snapshot reports this computer's only publisher regardless of which
// server is being browsed. Never reveal previews on a failed or stale poll.
let captureRevision = 0
let starting = false
export async function startSharing(...args: Parameters<typeof start>) {
  if (starting) throw new Error('Another share is starting.')
  starting = true
  const prior = useStreams.getState().broadcasting
  flushSync(() => useStreams.setState({ broadcasting: true }))
  try {
    await start(...args)
  } catch (error) {
    useStreams.setState({ broadcasting: prior })
    throw error
  } finally {
    starting = false
    captureRevision++
    refreshPlayers(args[0])
  }
}

// Ignore snapshots started before a local change to a share or player.
const epochs = new Map<string, number>()
export function replaceShare(previousId: string, share: Share) {
  const server = share.server
  const current = useStreams.getState().views[server]
  if (!current?.share || ['stopped', 'stopping'].includes(current.share.state)) return false
  // A poll can observe the transition before its reply, or already be on a
  // later source. Neither case should overwrite the newer snapshot.
  if (current.share.id === share.id) return true
  if (current.share.id !== previousId) return false
  epochs.set(server, (epochs.get(server) ?? 0) + 1)
  useStreams.setState(({ views }) => ({ views: { ...views, [server]: { ...current, share } } }))
  return true
}
export function updateShare(
  share: Share,
  patch: Partial<Pick<Share, 'sound' | 'preset'>> | Pick<Share, 'resumePreset'>,
) {
  const { server, id } = share
  const view = useStreams.getState().views[server]
  const active = view?.share
  const state = 'resumePreset' in patch ? 'paused' : 'sharing'
  if (!view || active?.id !== id || active.state !== state) return false
  epochs.set(server, (epochs.get(server) ?? 0) + 1)
  useStreams.setState(({ views }) => ({
    views: { ...views, [server]: { ...view, share: { ...active, ...patch } } },
  }))
  return true
}

export function updateWatching(server: string, update: (watching: Watching[]) => Watching[]) {
  epochs.set(server, (epochs.get(server) ?? 0) + 1)
  useStreams.setState(({ views }) => {
    const view = views[server]
    return view
      ? { views: { ...views, [server]: { ...view, watching: update(view.watching) } } }
      : {}
  })
}

export function locateViewer(server: string, track: number, focus = true) {
  const view = useStreams.getState().views[server]
  const share = view?.tracks.find((item) => item.track === track)
  if (!share) return
  useVoiceStore.getState().select(server, share.channel)
  useStreams.setState((s) => ({
    request: { server, track, focus, sequence: (s.request?.sequence ?? 0) + 1 },
  }))
}

/** The same share can be on screen in Channels, the room and Members. */
export async function openViewer(server: string, track: number) {
  const key = `${server}:${track}`
  const { opening } = useStreams.getState()
  if (opening.has(key)) return
  const existing = useStreams.getState().views[server]?.watching.some((v) => v.track === track)
  useStreams.setState({ opening: new Set(opening).add(key), retry: undefined })
  try {
    const result = await watch(server, track)
    const view = useStreams.getState().views[server]
    if (!view?.tracks.some((t) => t.track === track)) return
    updateWatching(server, (current) => [...current.filter((v) => v.track !== track), result])
    if (!result.popped) locateViewer(server, track, existing)
  } catch (e) {
    // Refocusing an existing pop-out is a row-specific error. A failed
    // start needs a retry even if the initiating menu is already closed.
    if (existing) throw e
    const seat = useVoiceStore.getState().active
    const share = useStreams.getState().views[server]?.tracks.find((t) => t.track === track)
    if (seat?.ready && seat.serverId === server && seat.channelId === share?.channel) {
      locateViewer(server, track)
      useStreams.setState({ retry: { server, track } })
    }
  } finally {
    const pending = new Set(useStreams.getState().opening)
    pending.delete(key)
    useStreams.setState({ opening: pending })
  }
}

const observers = new Map<string, { count: number; stop: () => void; refresh: () => void }>()
export function refreshPlayers(server: string) {
  observers.get(server)?.refresh()
}
export function useStreamPolling(server?: string) {
  useEffect(() => {
    if (!server || !isTauri()) return
    let observer = observers.get(server)
    if (!observer) {
      let live = true
      let timer: ReturnType<typeof setTimeout> | undefined
      let current = 0
      const poll = async () => {
        const generation = ++current
        const epoch = epochs.get(server)
        const revision = captureRevision
        try {
          const view = await snapshot(server)
          if (live && generation === current && epoch === epochs.get(server)) {
            // Automatic resume completes on the capture worker, without a button reply.
            const previous = useStreams.getState().views[server]?.share
            const next = view.share
            if (
              previous?.pauseOrigin === 'minimized' &&
              previous.server === server &&
              next?.server === server &&
              next.state === 'sharing' &&
              previous.resumePreset === next.preset
            )
              remember(server, next.preset, next.cursor)
            useStreams.setState((s) => {
              const broadcasting =
                starting || revision !== captureRevision
                  ? s.broadcasting
                  : !!view.share && view.share.state !== 'stopped'
              return JSON.stringify(s.views[server]) === JSON.stringify(view) &&
                broadcasting === s.broadcasting
                ? s
                : { views: { ...s.views, [server]: view }, broadcasting }
            })
          }
        } catch {
          if (live && generation === current && epoch === epochs.get(server))
            useStreams.setState((s) => {
              const views = { ...s.views }
              delete views[server]
              return { views }
            })
        }
        if (live && generation === current) timer = setTimeout(() => void poll(), 500)
      }
      observer = {
        count: 0,
        refresh: () => {
          clearTimeout(timer)
          void poll()
        },
        stop: () => {
          live = false
          clearTimeout(timer)
        },
      }
      observers.set(server, observer)
      void poll()
    }
    observer.count++
    return () => {
      if (--observer.count === 0) {
        observer.stop()
        observers.delete(server)
      }
    }
  }, [server])
}
