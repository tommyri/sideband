/* PROOF OF CONCEPT, never merged. The first time, this window makes a throwaway
   profile and joins the local server by itself. */
import { approveFingerprint, connect, createChannel } from '../../lib/api'
import { createInvite } from '../admin/invites'
import { invokeBridge } from '../../lib/tauri'
import { useAppStore } from '../../store/app-store'
import { reconnect } from '../onboarding/reconnect'
import { createLocalProfile, getLocalProfile } from '../onboarding/localProfile'

interface Join {
  host: string
  port: number
  httpsPort: number
  fingerprint: string
  invite: string
  name: string
}
export async function joinLocalServer() {
  const join = await invokeBridge<Join | null>('apps_join')
  if (!join) {
    // Later starts: straight back in.
    const app = useAppStore.getState(), server = app.servers[0]
    if (!server || server.status.kind === 'connected') return
    app.applyReconnectResult(await reconnect(server))
    app.selectServer(server.id)
    return
  }
  if (!(await getLocalProfile())) await createLocalProfile(join.name)
  const address = { host: join.host, port: join.port, httpsPort: join.httpsPort }
  await approveFingerprint({ ...address, fingerprint: join.fingerprint }).catch(() => {})
  const result = await connect({
    ...address,
    username: join.name.toLowerCase(),
    mode: 'profile',
    inviteCode: join.invite,
  })
  useAppStore.getState().addConnection(result, address)
  await invokeBridge('apps_joined')
  if (join.name === 'Noah') return
  // Somewhere to post apps, and an invite for the second window.
  const server = result.serverId
  await createChannel({
    serverId: server, kind: 2, name: 'app-workshop', parentId: null, position: 1, topic: null,
  })
  const invite = await createInvite({ serverId: server, maxUses: null, expiresInHours: null })
  await invokeBridge('apps_invite', { join: { ...join, invite: invite.code, name: 'Noah' } })
}
