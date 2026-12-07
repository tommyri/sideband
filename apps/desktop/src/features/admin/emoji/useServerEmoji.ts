import { useEffect, useState } from 'react'
import { errorText } from '../../../lib/errors'
import { getEmoji, listenForEmoji, type EmojiSetView } from '../../emoji/api'

export type ServerEmoji =
  { state: 'loading' } | { state: 'failed'; error: string } | { state: 'ready'; set: EmojiSetView }

/**
 * The server's emoji set for the management page, read again from the shell
 * whenever `ss://emoji` reports a change to it. The shell applies each change
 * before it sends the event, and command replies never change the set.
 */
export function useServerEmoji(serverId: string): ServerEmoji {
  const [result, setResult] = useState<{ serverId: string; value: ServerEmoji }>({
    serverId,
    value: { state: 'loading' },
  })
  useEffect(() => {
    let live = true
    let generation = 0
    let unlisten: (() => void) | undefined
    const load = () => {
      const request = ++generation
      getEmoji(serverId).then(
        (set) => {
          if (live && request === generation)
            setResult({ serverId, value: { state: 'ready', set } })
        },
        (error) => {
          if (live && request === generation)
            setResult({ serverId, value: { state: 'failed', error: errorText(error) } })
        },
      )
    }
    // Listen first, so a change made while the first read runs is not missed.
    void listenForEmoji((event) => {
      if (event.serverId === serverId) load()
    }).then(
      (stop) => {
        if (live) unlisten = stop
        else stop()
        if (live) load()
      },
      () => {
        if (live) load()
      },
    )
    return () => {
      live = false
      unlisten?.()
    }
  }, [serverId])
  return result.serverId === serverId ? result.value : { state: 'loading' }
}
