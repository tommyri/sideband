import { connect } from '../../lib/api'
import type { ServerSummary } from '../../lib/bindings'

import type { StartupAttempt } from '../../lib/generated/StartupAttempt'

export function reconnect(server: ServerSummary, startup?: StartupAttempt & { profileId: string }) {
  return connect({
    host: server.host,
    port: server.port,
    httpsPort: server.httpsPort,
    ...(startup
      ? {
          profileId: startup.profileId,
          startup: { userId: startup.userId, attempt: startup.attempt },
        }
      : server.profileSelection?.defaultId
        ? {
            profileId: server.profileSelection.defaultId,
            defaultRevision: server.profileSelection.revision,
          }
        : {}),
    mode: startup || server.profileUsername ? 'linkedProfile' : 'saved',
    username: '',
    inviteCode: '',
  })
}
