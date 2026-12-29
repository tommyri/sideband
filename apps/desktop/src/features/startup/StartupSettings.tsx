import { useAppStore } from '../../store/app-store'
import { serverName } from '../../lib/serverName'
import { Choice } from './Choice'
import { sameTarget, useStartupPreference } from './preference'
import './startup.css'

export function StartupSettings() {
  const servers = useAppStore((app) => app.servers)
  const { preferred, select, error } = useStartupPreference()
  const choices = servers.flatMap((server) =>
    (server.profileSelection?.memberships ?? []).map(({ profileId, userId, name }) => ({
      title: 'Connect to ' + serverName(server),
      detail:
        `Start on Welcome as ${name}, with voice off.` +
        (servers.some((other) => other.id !== server.id && serverName(other) === serverName(server))
          ? ' ' + server.host + (server.port === 443 ? '' : ':' + server.port)
          : ''),
      target: { serverId: server.id, profileId, userId },
      selected: sameTarget(preferred, { serverId: server.id, profileId, userId }),
    })),
  )
  const manual = {
    title: 'Show Home',
    detail: 'Choose a server each time.',
    target: null,
    selected: !preferred,
  }
  return (
    <section className="startup-settings">
      <h3 id="startup-options">When Sideband opens</h3>
      <div role="group" aria-labelledby="startup-options">
        {[manual, ...choices].map(({ title, detail, target, selected }) => (
          <Choice
            key={target ? target.serverId + '/' + target.profileId : 'manual'}
            title={title}
            detail={detail}
            selected={selected}
            choose={() => select(target)}
          />
        ))}
      </div>
      <p>Changes apply on the next launch, on this device only.</p>
      {error && <p role="alert">{error}</p>}
    </section>
  )
}
