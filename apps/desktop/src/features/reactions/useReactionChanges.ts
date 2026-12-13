// This member's reaction changes in one conversation (#79). A change shows
// at once (optimistic) and is sent; while one is on its way, a further click
// on the same counter only changes what is wanted, and the next request
// follows. A refusal takes the counter back to the server's state, and the
// toast says why, even after the conversation has closed. An accepted change
// is kept until the conversation's snapshot shows it (the server's reply can
// arrive before its event), or for `HOLD_MS` at most.
import { useCallback, useEffect, useRef, useState } from 'react'
import { showToast } from '../../components/toast-store'
import { react, reactionError } from './api'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
import { refreshEmojiSet } from '../emoji/emojiSets'
import { spokenEmoji, toastText, type Pending } from './model'

/** How long an accepted change waits for the snapshot to show it. */
export const HOLD_MS = 5000

/** A change being sent, or accepted (`held`) and waiting for the snapshot. */
type Entry = Pending & { held?: boolean }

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
  const wanted = useRef(new Map<string, Entry>())
  const running = useRef(new Set<string>())
  const holds = useRef(new Map<string, ReturnType<typeof setTimeout>>())
  const alive = useRef(true)
  useEffect(() => {
    alive.current = true
    const timers = holds.current
    return () => {
      alive.current = false
      for (const timer of timers.values()) clearTimeout(timer)
      timers.clear()
    }
  }, [])
  const latest = useRef({ server, serverName, place, refresh })
  useEffect(() => {
    latest.current = { server, serverName, place, refresh }
  })

  const publish = useCallback(() => {
    if (!alive.current) return
    const next = new Map<string, Map<string, Pending>>()
    for (const [id, { emoji, want }] of wanted.current) {
      const [message, key] = id.split('\n') as [string, string]
      const forMessage = next.get(message) ?? new Map<string, Pending>()
      forMessage.set(key, { emoji, want })
      next.set(message, forMessage)
    }
    setChanges(next)
  }, [])

  const release = useCallback((id: string) => {
    clearTimeout(holds.current.get(id))
    holds.current.delete(id)
    wanted.current.delete(id)
  }, [])

  const say = (text: string) => {
    // The same words twice are still read.
    setAnnouncement('')
    setTimeout(() => {
      if (alive.current) setAnnouncement(text)
    }, 0)
  }

  const run = useCallback(
    async (message: string, key: string) => {
      const id = `${message}\n${key}`
      if (running.current.has(id)) return
      running.current.add(id)
      try {
        for (;;) {
          const sent = wanted.current.get(id)
          if (!sent || sent.held) return
          const { server } = latest.current
          try {
            await react(
              server,
              message,
              key.startsWith('c:') || key.startsWith('l:') ? key : sent.emoji,
              sent.want,
            )
          } catch (error) {
            const refusal = reactionError(error)
            if (refusal?.code === 'emoji_removed') refreshEmojiSet(server)
            const now = wanted.current.get(id)
            release(id)
            publish()
            // A refusal of what is no longer wanted (clicked back meanwhile)
            // leaves things as wanted: nothing to say.
            if (!now || now.want === sent.want) {
              const { serverName, place } = latest.current
              showToast(toastText(refusal, sent.emoji, sent.want, serverName, place))
            }
            if (alive.current) void latest.current.refresh()
            return
          }
          const now = wanted.current.get(id)
          if (now && now.want !== sent.want) continue
          if (!alive.current) return
          // Accepted: held until the snapshot shows it.
          wanted.current.set(id, { ...sent, held: true })
          clearTimeout(holds.current.get(id))
          holds.current.set(
            id,
            setTimeout(() => {
              if (!wanted.current.get(id)?.held) return
              release(id)
              publish()
              void latest.current.refresh()
            }, HOLD_MS),
          )
          say(`${sent.want ? 'Added' : 'Removed'} ${spokenEmoji(sent.emoji)}`)
          void latest.current.refresh()
          return
        }
      } finally {
        running.current.delete(id)
      }
    },
    [publish, release],
  )

  /** Add (`want`) or remove this member's reaction with `emoji`. */
  const change = useCallback(
    (message: string, emoji: string, want: boolean, key: string) => {
      const id = `${message}\n${key}`
      clearTimeout(holds.current.get(id))
      holds.current.delete(id)
      wanted.current.set(id, { emoji, want })
      publish()
      void run(message, key)
    },
    [publish, run],
  )

  /**
   * Drops accepted changes the conversation's messages now show, and those
   * of messages no longer among them.
   */
  const settle = useCallback(
    (messages: readonly BridgeMessage[]) => {
      if (![...wanted.current.values()].some((entry) => entry.held)) return
      const byId = new Map(messages.map((m) => [m.id, m]))
      let dropped = false
      for (const [id, entry] of wanted.current) {
        if (!entry.held) continue
        const [messageId, key] = id.split('\n') as [string, string]
        const message = byId.get(messageId)
        const mine = !!message?.reactions?.find((r) => r.key === key)?.me
        if (!message || mine === entry.want) {
          release(id)
          dropped = true
        }
      }
      if (dropped) publish()
    },
    [publish, release],
  )

  return { changes, change, settle, announcement }
}
