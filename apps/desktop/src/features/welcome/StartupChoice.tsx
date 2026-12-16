import { Check } from 'lucide-react'
import { useId } from 'react'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import type { ServerView } from '../../lib/generated/ServerView'
import { serverName } from '../../lib/serverName'
import { useAppStore } from '../../store/app-store'
import { membership, sameTarget, useStartupPreference } from '../startup/preference'

export function StartupChoice({ server, view }: { server: ServerSummary; view: ServerView }) {
  const { preferred, select, error } = useStartupPreference()
  const previous = useAppStore((s) => s.servers.find((item) => item.id === preferred?.serverId))
  const description = useId()
  const profileId = view.ownIdentity?.profileId
  if (!profileId || server.status.kind !== 'connected') return null

  const target = { serverId: server.id, profileId, userId: view.ownUserId }
  const saved = membership(server, target)
  if (!saved) return null

  const checked = sameTarget(preferred, target)
  let hint = `On this device only. You’ll start on Welcome as ${saved.name}, with voice off.`
  if (checked) {
    hint = `On this device, you’ll start here as ${saved.name}. Change this in Settings → Startup.`
  } else if (previous && preferred) {
    if (previous.id !== server.id) {
      hint = `This would replace ${serverName(previous)} as your startup server on this device.`
    } else {
      const name = membership(previous, preferred)?.name
      if (name) hint = `This would replace ${name} with ${saved.name} for startup on this device.`
    }
  }
  return (
    <footer className="welcome-startup">
      <label>
        <input
          type="checkbox"
          checked={checked}
          aria-describedby={description}
          onChange={(e) => select(e.currentTarget.checked ? target : null)}
        />
        <Check size={16} aria-hidden="true" />
        <span>Connect to {serverName(server)} when Sideband starts</span>
      </label>
      <div id={description}>{hint}</div>
      {error && <div role="alert">{error}</div>}
    </footer>
  )
}
