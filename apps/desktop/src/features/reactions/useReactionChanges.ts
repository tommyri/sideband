// This member's reaction changes in one conversation (#79). A change shows
// at once (optimistic) and is sent; while one is on its way, a further click
// on the same counter only changes what is wanted, and the next request
// follows. A refusal takes the counter back to the server's state, and the
// toast says why. Changes are dropped once the conversation has read the
// cache again after the server answered, so nothing flickers.
import { useCallback, useEffect, useRef, useState } from 'react'
import { showToast } from '../../components/toast-store'
import { react, reactionError } from './api'
import { reactionKey, spokenEmoji, toastText, type Pending } from './model'

type Changes = ReadonlyMap<string, ReadonlyMap<string, Pending>>
const none: Changes = new Map()

export function useReactionChanges({
  server,
  serverName,
  place,
  refresh,
}: {
  server: string
  serverName: string
  /** The conversation in copy: “#general”, or a DM's name. */
  place: string
  /** Reads the conversation's snapshot again. */
  refresh: () => Promise<void>
}) {
  const [changes, setChanges] = useState<Changes>(none)
  const [announcement, setAnnouncement] = useState('')
  const wanted = useRef(new Map<string, Pending>())
  const running = useRef(new Set<string>())
  const alive = useRef(true)
  useEffect(() => {
    alive.current = true
    return () => {
      alive.current = false
    }
  }, [])
  const latest = useRef({ server, serverName, place, refresh })
  useEffect(() => {
    latest.current = { server, serverName, place, refresh }
  })

  const publish = useCallback(() => {
    const next = new Map<string, Map<string, Pending>>()
    for (const [id, pending] of wanted.current) {
      const [message, key] = id.split('\n') as [string, string]
      const forMessage = next.get(message) ?? new Map<string, Pending>()
      forMessage.set(key, pending)
      next.set(message, forMessage)
    }
    setChanges(next)
  }, [])

  const say = (text: string) => {
    // The same words twice are still read.
    setAnnouncement('')
    requestAnimationFrame(() => {
      if (alive.current) setAnnouncement(text)
    })
  }

  const run = useCallback(
    async (message: string, key: string) => {
      const id = `${message}\n${key}`
      if (running.current.has(id)) return
      running.current.add(id)
      try {
        for (;;) {
          const sent = wanted.current.get(id)
          if (!sent) return
          const { server } = latest.current
          try {
            await react(server, message, sent.emoji, sent.want)
          } catch (error) {
            wanted.current.delete(id)
            if (!alive.current) return
            publish()
            const { serverName, place } = latest.current
            showToast(toastText(reactionError(error), sent.emoji, sent.want, serverName, place))
            void latest.current.refresh()
            return
          }
          if (!alive.current) return
          await latest.current.refresh()
          const now = wanted.current.get(id)
          if (now && now.want !== sent.want) continue
          wanted.current.delete(id)
          publish()
          say(`${sent.want ? 'Added' : 'Removed'} ${spokenEmoji(sent.emoji)}`)
          return
        }
      } finally {
        running.current.delete(id)
      }
    },
    [publish],
  )

  /** Add (`want`) or remove this member's reaction with `emoji`. */
  const change = useCallback(
    (message: string, emoji: string, want: boolean) => {
      const key = reactionKey(emoji)
      wanted.current.set(`${message}\n${key}`, { emoji, want })
      publish()
      void run(message, key)
    },
    [publish, run],
  )

  return { changes, change, announcement }
}
