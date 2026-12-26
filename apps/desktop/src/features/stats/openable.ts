import { useEffect, useState } from 'react'
import type { StatsMessage } from '../../lib/generated/StatsMessage'
import { useAppStore } from '../../store/app-store'
import { messageContext } from '../chat/api'

/** The most loved message that the member can still open. */
export function useOpenable(loved: StatsMessage[], profileId: string) {
  const [found, setFound] = useState<StatsMessage | null>(null)
  const connected = useAppStore((s) =>
    s.servers
      .filter((v) => v.status.kind === 'connected' && v.connectedProfileId === profileId)
      .map((v) => v.id)
      .join('\n'),
  )
  useEffect(() => {
    let live = true
    const servers = connected.split('\n')
    async function find() {
      for (const message of loved) {
        if (!servers.includes(message.server)) continue
        const there = await messageContext(message.server, message.channel, message.id).then(
          () => true,
          () => false,
        )
        if (!live) return
        if (there) return setFound(message)
      }
      setFound(null)
    }
    void find()
    return () => {
      live = false
    }
  }, [loved, connected])
  return found && loved.includes(found) ? found : null
}
