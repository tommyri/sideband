import { useEffect, useEffectEvent } from 'react'
import { create } from 'zustand'
import type { FollowedTopicView } from '../../lib/generated/FollowedTopicView'
import { invokeBridge } from '../../lib/tauri'
import { onChatEvent } from '../chat/api'

/** The IDs of the topics this member follows, by account. Absent until read. */
const useFollows = create<Record<string, ReadonlySet<string>>>(() => ({}))
const account = (server: string, own: string) => JSON.stringify([server, own])

// A list read before a change must not undo it.
const changes = new Map<string, number>()
function mark(key: string, topic: string, followed: boolean) {
  changes.set(key, (changes.get(key) ?? 0) + 1)
  const known = useFollows.getState()[key]
  if (!known || known.has(topic) === followed) return
  const next = new Set(known)
  if (followed) next.add(topic)
  else next.delete(topic)
  useFollows.setState({ [key]: next })
}

/** What this member follows on a server, by name. */
export async function loadFollows(server: string, own: string): Promise<FollowedTopicView[]> {
  const key = account(server, own)
  for (;;) {
    const before = changes.get(key)
    const rows = await invokeBridge<FollowedTopicView[]>('followed_topics', { serverId: server })
    if (changes.get(key) !== before) continue
    useFollows.setState({ [key]: new Set(rows.map(({ id }) => id)) })
    return rows
  }
}

/** Follows a topic or stops. Rejects when that didn't happen. */
export async function setFollowed(server: string, own: string, topic: string, followed: boolean) {
  const key = account(server, own)
  try {
    await invokeBridge<void>('follow_topic', { serverId: server, topicId: topic, followed })
    mark(key, topic, followed)
  } catch (error) {
    // The answer may be all that was lost, so look at what the server has.
    const rows = await loadFollows(server, own).catch(() => null)
    if (rows?.some(({ id }) => id === topic) !== followed) throw error
  }
}

/**
 * The topics this member follows, or undefined until they are known. Kept up
 * to date with other devices while `active`.
 */
export function useFollowed(server: string, own: string | null, active: boolean) {
  const load = useEffectEvent(() => {
    if (own) void loadFollows(server, own).catch(() => {})
  })
  useEffect(() => {
    if (!own || !active) return
    load()
    return onChatEvent(({ serverId, event }) => {
      if (serverId !== server) return
      if (event.kind === 'resynced') load()
      if (event.kind === 'topicFollowChanged')
        mark(account(server, own), event.topic, event.followed)
    })
  }, [server, own, active])
  return useFollows((s) => (own ? s[account(server, own)] : undefined))
}
