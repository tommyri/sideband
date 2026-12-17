import { useEffect } from 'react'
import { create } from 'zustand'
import { useVoiceStore } from '../voice/store'
import { isTauri } from '../../lib/tauri'
import { snapshot, watch, type Share, type Snapshot, type Watching } from './api'

export const useStreams = create<{
  views: Record<string, Snapshot>
  opening: ReadonlySet<string>
  request?: { server: string; track: number; focus: boolean; sequence: number }
  failure?: { label: string; message: string }
}>(() => ({ views: {}, opening: new Set() }))

// Ignore snapshots started before a local change to a share or player.
const epochs = new Map<string, number>()
export function replaceShare(share: Share) {
  const server = share.server
  epochs.set(server, (epochs.get(server) ?? 0) + 1)
  useStreams.setState(({ views }) => {
    const current = views[server]
    if (!current?.share || ['stopped', 'stopping'].includes(current.share.state)) return {}
    return { views: { ...views, [server]: { ...current, share } } }
  })
}
export function updateShare(share: Share, patch: Partial<Pick<Share, 'sound' | 'preset'>>) {
  const { server, id } = share
  epochs.set(server, (epochs.get(server) ?? 0) + 1)
  useStreams.setState(({ views }) => {
    const view = views[server]
    if (view?.share?.id !== id || view.share.state !== 'sharing') return {}
    return { views: { ...views, [server]: { ...view, share: { ...view.share, ...patch } } } }
  })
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
  useStreams.setState({ opening: new Set(opening).add(key) })
  try {
    const result = await watch(server, track)
    const view = useStreams.getState().views[server]
    if (!view?.tracks.some((t) => t.track === track)) return
    const existing = view.watching.some((v) => v.track === track)
    updateWatching(server, (current) => [...current.filter((v) => v.track !== track), result])
    if (!result.popped) locateViewer(server, track, existing)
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
        try {
          const view = await snapshot(server)
          if (live && generation === current && epoch === epochs.get(server))
            useStreams.setState((s) =>
              JSON.stringify(s.views[server]) === JSON.stringify(view)
                ? s
                : { views: { ...s.views, [server]: view } },
            )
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
