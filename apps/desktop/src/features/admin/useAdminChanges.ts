import { useEffect, useEffectEvent, useMemo, useRef } from 'react'
import type { ClientEventPayload } from '../../lib/generated/ClientEventPayload'
import type { MemberView } from '../../lib/generated/MemberView'
import { onConversationChange, revisions } from '../../lib/view-revisions'
import { onChatEvent } from '../chat/api'

/** The viewer lost the right to what they read. Any other failure says nothing
 * about the content already on screen. */
export const accessDenied = (error: unknown) =>
  !!error && typeof error === 'object' && 'code' in error && error.code === 'forbidden'

/** Tells an open administration page to refresh when roles, permissions or one
 * of `kinds` changed, or after missed events. Pass `members` on a page that
 * also depends on who has joined or left. Presence and profile changes never
 * refresh a page: names and pictures come from the live server view. */
export function useAdminChanges(
  server: string,
  refresh: () => void,
  { kinds = [], members }: { kinds?: ClientEventPayload['kind'][]; members?: MemberView[] } = {},
) {
  const changed = useEffectEvent(refresh)
  const listens = useEffectEvent((kind: ClientEventPayload['kind']) => kinds.includes(kind))
  useEffect(() => {
    const stop = onChatEvent(({ serverId, event }) => {
      if (serverId !== server) return
      // membersChanged covers presence, profiles and roles alike. A session
      // with a stamp announces permission changes and recovery separately.
      const access = event.kind === 'membersChanged' || event.kind === 'resynced'
      if (access ? !revisions.scoped(server) : listens(event.kind)) changed()
    })
    const stopViews = onConversationChange((id, channel, revoked) => {
      if (id === server && channel === undefined && !revoked) changed()
    })
    return () => {
      stop()
      stopViews()
    }
  }, [server])
  const roster = useMemo(
    () =>
      members
        ?.filter((m) => !m.deleted)
        .map((m) => m.id)
        .sort()
        .join(),
    [members],
  )
  const seen = useRef(roster)
  useEffect(() => {
    if (seen.current === roster) return
    seen.current = roster
    changed()
  }, [roster])
}
