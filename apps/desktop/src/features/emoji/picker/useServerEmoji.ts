// The server's custom emoji set for the picker: `get_emoji` when it opens,
// fetched again after each `ss://emoji` change for that server. T-124's
// `useEmojiSet` does the same for chat; they can be merged.
import { useEffect, useState } from 'react'
import { getEmoji, listenForEmoji, type EmojiSetView } from '../api'

export type ServerEmoji = { set: EmojiSetView | null; loading: boolean }

export function useServerEmoji(server: string): ServerEmoji {
  const [state, setState] = useState<ServerEmoji>({ set: null, loading: true })
  useEffect(() => {
    let live = true
    let generation = 0
    const load = () => {
      const mine = ++generation
      getEmoji(server).then(
        (set) => {
          if (live && mine === generation) setState({ set: set ?? null, loading: false })
        },
        () => {
          // Outside the app shell (or before the server is known) there is no
          // set: the picker shows standard emoji only.
          if (live && mine === generation) setState({ set: null, loading: false })
        },
      )
    }
    load()
    let unlisten: (() => void) | undefined
    listenForEmoji((event) => {
      if (event.serverId === server) load()
    }).then(
      (stop) => {
        if (live) unlisten = stop
        else stop()
      },
      () => {},
    )
    return () => {
      live = false
      unlisten?.()
    }
  }, [server])
  return state
}
