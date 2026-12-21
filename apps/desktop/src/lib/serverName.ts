import type { ProbeInput } from './generated/ProbeInput'
import type { ServerSummary } from './generated/ServerSummary'

/**
 * The name this member sees for a server: their own name for it, or the
 * server's. Text meant for other people, such as invitations, uses `label`.
 */
export function serverName(
  server: Pick<ServerSummary, 'label' | 'localName' | 'deviceName'>,
): string {
  return server.deviceName ?? server.localName ?? server.label
}

/** Join and sync use public server identities, including when a local alias
 * is set. Match both ports to avoid mixing identities from adjacent services. */
export function liveIdentity<T extends { name: string; hasPublicIcon: boolean }>(
  servers: ServerSummary[],
  target: ProbeInput,
  original: T,
): T & { iconRevision?: string } {
  const appearance = servers.find(
    (server) =>
      server.status.kind === 'connected' &&
      server.host === target.host &&
      server.port === target.port &&
      server.httpsPort === target.httpsPort,
  )?.appearance
  if (!appearance) return original
  return {
    ...original,
    name: appearance.name,
    hasPublicIcon: appearance.hasPublicIcon,
    iconRevision: appearance.revision,
  }
}
