import { useEffect, useReducer, useState } from 'react'
import { errorText } from '../../lib/errors'
import type { PostingStatus } from '../../lib/generated/PostingStatus'
import { invokeBridge } from '../../lib/tauri'
import { useTime } from '../display/time'
import { onChatEvent } from '../chat/api'

export function useDeadline(until: number | null) {
  const time = useTime()
  if (!until) return ''
  const day = time.date.format(until) === time.date.format() ? 'today' : time.shortDay.format(until)
  return time.clock.format(until) + ' ' + day
}

export type PostingWait = {
  timeoutUntil: number | null
  reason: string
  slowUntil: number | null
}

type Snapshot = { scope: string; room?: string; wait?: PostingWait; error?: string }

// Convert relative waits once at receipt so a member with a skewed clock
// doesn't wait for the server's wall time to arrive on their device.
function postingWait(status: PostingStatus, now: number): PostingWait {
  const deadline = (end: number | null) =>
    end && end > status.serverTime ? now + (end - status.serverTime) : null
  const timeoutUntil = deadline(status.timeoutUntil)
  return {
    timeoutUntil,
    reason: timeoutUntil ? status.reason : '',
    slowUntil: deadline(status.slowModeUntil),
  }
}

/** Only the visible workspace and an authorized, open member menu subscribe.
 * Expiry is local. Server events contain the member ID and no private reason. */
export function usePostingStatus(
  server: string,
  own: string | undefined,
  { target, channel, interval }: { target?: string; channel?: string; interval?: number } = {},
) {
  const user = target ?? own
  const scope = JSON.stringify([server, own, user])
  const [snapshot, setSnapshot] = useState<Snapshot>()
  const [revision, refresh] = useReducer((v: number) => v + 1, 0)
  const room = interval ? channel : undefined
  useEffect(() => {
    if (!own || !user) return
    let sequence = 0
    const load = async () => {
      const request = ++sequence
      try {
        const status = await invokeBridge<PostingStatus>('get_posting_status', {
          serverId: server,
          userId: target ?? null,
          channelId: room ?? null,
        })
        if (request === sequence)
          setSnapshot({ scope, wait: postingWait(status, Date.now()), room })
      } catch (error) {
        if (request === sequence)
          setSnapshot((old) => ({
            ...(old?.scope === scope ? old : {}),
            scope,
            error: errorText(error),
          }))
      }
    }
    const stop = onChatEvent(({ serverId, event }) => {
      if (serverId !== server) return
      // Room interval and effective permissions arrive through their views.
      // A generic membersChanged also fires on every presence change.
      if (
        event.kind === 'resynced' ||
        (event.kind === 'memberTimeoutChanged' && event.user === user)
      )
        void load()
    })
    void load()
    return () => {
      sequence++
      stop()
    }
  }, [server, scope, own, user, target, room, interval, revision])

  const current = snapshot?.scope === scope && own ? snapshot : undefined
  const wait = current?.wait
  useEffect(() => {
    if (!wait) return
    const { timeoutUntil, slowUntil } = wait
    if (!timeoutUntil && !slowUntil) return
    const deadline = Math.min(timeoutUntil ?? Infinity, slowUntil ?? Infinity)
    const timer = window.setTimeout(
      () => {
        const now = Date.now()
        setSnapshot((s) =>
          s?.wait !== wait
            ? s
            : {
                ...s,
                wait: {
                  timeoutUntil: timeoutUntil && timeoutUntil > now ? timeoutUntil : null,
                  slowUntil: slowUntil && slowUntil > now ? slowUntil : null,
                  reason: timeoutUntil && timeoutUntil > now ? wait.reason : '',
                },
              },
        )
      },
      Math.max(0, deadline - Date.now()),
    )
    return () => window.clearTimeout(timer)
  }, [wait])
  return {
    ready: !!wait,
    error: current?.error,
    timeoutUntil: wait?.timeoutUntil ?? null,
    reason: wait?.reason ?? '',
    slowUntil: room && room === current?.room ? (wait?.slowUntil ?? null) : null,
    refresh,
  }
}
