import type {
  AppSnapshot,
  ApproveFingerprintInput,
  ConnectInput,
  ConnectResult,
  CreateChannelInput,
  SendMessageInput,
  ServerSummary,
  ProbeInput,
  ServerProbe,
} from './bindings'
import { invokeBridge, isTauri } from './tauri'

const previewServer: ServerSummary = {
  id: 'preview.local:5781',
  label: 'Product Studio',
  host: 'preview.local',
  port: 5781,
  httpsPort: 5781,
  unread: 0,
  status: { kind: 'connected' },
}

export async function getSnapshot(): Promise<AppSnapshot> {
  if (!isTauri()) return { servers: [previewServer] }
  return invokeBridge<AppSnapshot>('get_snapshot')
}

export async function connect(
  input: ConnectInput,
  options?: { membershipOnly?: boolean; expectedUserId?: string },
): Promise<ConnectResult> {
  if (!isTauri()) {
    throw new Error('Open the installed desktop app to connect to a real server.')
  }
  return invokeBridge<ConnectResult>('connect', { input, ...options })
}

export async function approveFingerprint(input: ApproveFingerprintInput): Promise<void> {
  return invokeBridge<void>('approve_fingerprint', { input })
}

export function probeServer(input: ProbeInput, invitationIdentity?: string): Promise<ServerProbe> {
  return invokeBridge('probe_server', { input, invitationIdentity })
}
export function getPublicServerIcon(input: ProbeInput): Promise<string> {
  return invokeBridge('get_public_server_icon', { input })
}
export function enablePublicCertificate(input: ProbeInput): Promise<ServerProbe> {
  return invokeBridge('use_public_certificate', { input })
}
export async function removeServer(serverId: string, localOnly = false): Promise<void> {
  await invokeBridge('remove_server', { serverId, ...(localOnly && { localOnly }) })
  // Removing a server also clears conversation identifiers saved by past builds.
  const prefix = `sideband.conversation.${encodeURIComponent(serverId)}/`
  try {
    for (const entry of Object.keys(localStorage))
      if (entry.startsWith(prefix)) localStorage.removeItem(entry)
  } catch {
    // Local storage may be disabled.
  }
}

// The sidebar observer and Load more can request the same cursor concurrently.
const dmPages = new Map<string, Promise<boolean>>()
export function loadDmPage(serverId: string) {
  const pending = dmPages.get(serverId)
  if (pending) return pending
  const request = invokeBridge<boolean>('load_dms', { serverId }).finally(() =>
    dmPages.delete(serverId),
  )
  dmPages.set(serverId, request)
  return request
}
export function reorderServers(serverIds: string[]): Promise<void> {
  return invokeBridge('reorder_servers', { serverIds })
}

/** Name a server for this member, or pass null to use the server's own name. */
export function renameServer(
  serverId: string,
  name: string | null,
  localOnly = false,
): Promise<void> {
  return invokeBridge(localOnly ? 'rename_on_device' : 'rename_server', { serverId, name })
}

export async function disconnect(serverId: string, startupAttempt?: string): Promise<void> {
  if (!isTauri()) return
  return invokeBridge<void>('disconnect', { serverId, startupAttempt })
}

export function sendMessage(input: SendMessageInput): Promise<string> {
  return invokeBridge<string>('send_message', { input })
}

export function createChannel(input: CreateChannelInput): Promise<string> {
  return invokeBridge<string>('create_channel', { input })
}
