import { stopPreview } from './api'

/** Plays one preview at a time. A new one stops the one before. */
export function createPlayer<Key>(
  /** What is heard now, for its Stop button. */
  onChange: (playing?: Key) => void,
  onError: (error: unknown) => void,
) {
  let current: AbortController | undefined
  let last = Promise.resolve()

  function stop() {
    if (!current) return
    current.abort()
    current = undefined
    onChange(undefined)
    void stopPreview().catch(() => {})
  }

  function play(key: Key, work: (signal: AbortSignal) => Promise<void>) {
    stop()
    const own = (current = new AbortController())
    onChange(key)
    const before = last
    last = (async () => {
      // The output has room for one, so the one before must be gone.
      await before
      if (own.signal.aborted) return
      try {
        await work(own.signal)
      } catch (e) {
        if (!own.signal.aborted) onError(e)
      }
      if (current !== own) return
      current = undefined
      onChange(undefined)
    })()
  }
  return { play, stop }
}
