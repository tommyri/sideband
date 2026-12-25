import { useState } from 'react'
import { serverName } from '../../lib/serverName'
import { refreshServers, useAppStore } from '../../store/app-store'
import { reconnect } from '../onboarding/reconnect'
import { stopLaunch, useLaunch } from '../startup/launch'
import { membership } from '../startup/preference'
import { getServerView, joinVoice } from '../voice/api'
import { cancelled, joinRoom, refreshVoice, useVoiceStore } from '../voice/store'
import type { VoiceReturn } from './returnToVoice'

export function UpdateReturn({ target, dismiss }: { target: VoiceReturn; dismiss: () => void }) {
  const { serverId, channelId, profileId, userId } = target
  const server = useAppStore((s) => s.servers.find((v) => v.id === serverId))
  const member = server && membership(server, target)
  const view = useVoiceStore((s) => s.views[serverId])
  const busy = useVoiceStore((s) => s.busy)
  const startup = useLaunch((s) => s.current)
  const [joining, setJoining] = useState(false)
  const [failed, setFailed] = useState(false)
  if (!server || !member || startup?.phase.kind === 'connecting') return null
  const connected = server.status.kind === 'connected'
  if (
    connected &&
    ((view && view.ownUserId !== userId) ||
      (server.connectedProfileId && server.connectedProfileId !== profileId))
  )
    return null
  const room = view?.channels.find((c) => c.id === channelId)
  const unavailable = connected && view && !room?.canJoin
  const name = room?.name ?? target.room
  const waiting = ['connecting', 'reconnecting', 'restoring'].includes(server.status.kind)
  async function rejoin() {
    if (!server || busy || joining) return
    setJoining(true)
    setFailed(false)
    if (startup) stopLaunch()
    useAppStore.getState().selectServer(serverId)
    const action = async (live: () => boolean) => {
      if (!connected) {
        const result = await reconnect(server, {
          profileId,
          userId,
          attempt: crypto.randomUUID(),
        })
        useAppStore.getState().applyReconnectResult(result)
        await refreshServers()
      }
      if (!live()) return
      const current = await getServerView(serverId)
      const app = useAppStore.getState()
      if (app.selectedServerId !== serverId || app.connectOpen) throw cancelled
      if (
        current.ownUserId !== userId ||
        !current.channels.find((c) => c.id === channelId)?.canJoin
      ) {
        await refreshVoice(serverId)
        throw cancelled
      }
      if (!live()) return
      await joinVoice(
        serverId,
        channelId,
        { muted: true, deafened: target.deafened },
        { userId, profileId },
      )
      await refreshVoice(serverId)
      if (live()) dismiss()
    }
    await joinRoom({ serverId, channelId }, { action, name })
    setFailed(!!useVoiceStore.getState().failed)
    setJoining(false)
  }
  return (
    <section className="update-return" aria-label="Return to voice">
      <div role="status">
        <strong title={name}>
          {unavailable
            ? `${target.room} is unavailable.`
            : joining
              ? `Joining ${name}…`
              : `Rejoin ${name}?`}
        </strong>
        <span title={`${serverName(server)} · ${member.name}`}>
          {serverName(server)} · {member.name}
        </span>
      </div>
      {!unavailable && !joining && (
        <button className="button primary" disabled={busy || waiting} onClick={() => void rejoin()}>
          {failed ? 'Try again' : 'Rejoin muted'}
        </button>
      )}
      {!joining && (
        <button className="button secondary" onClick={dismiss}>
          Dismiss
        </button>
      )}
    </section>
  )
}
