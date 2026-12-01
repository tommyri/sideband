import type { ServerSummary } from './generated/ServerSummary'

/**
 * The name this member sees for a server: their own name for it, or the
 * server's. Text meant for other people, such as invitations, uses `label`.
 */
export function serverName(server: Pick<ServerSummary, 'label' | 'localName'>): string {
  return server.localName ?? server.label
}
