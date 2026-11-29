import { connect } from '../../lib/api'
import type { ServerSummary } from '../../lib/bindings'

export function reconnect(server: ServerSummary) {
  return connect({
    host: server.host,
    port: server.port,
    httpsPort: server.httpsPort,
    ...(server.profileSelection?.defaultId
      ? {
          profileId: server.profileSelection.defaultId,
          defaultRevision: server.profileSelection.revision,
        }
      : {}),
    mode: server.profileUsername ? 'linkedProfile' : 'saved',
    username: '',
    password: '',
    inviteCode: '',
  })
}
