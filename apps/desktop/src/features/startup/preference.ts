import { create } from 'zustand'
import type { ServerSummary } from '../../lib/bindings'

export type StartupTarget = {
  serverId: string
  profileId: string
  // A profile slot such as "primary" can be reused. Bind it to the saved member.
  userId: string
}

const key = 'sideband.startup'

function read(): StartupTarget | null {
  try {
    const { serverId, profileId, userId } = JSON.parse(localStorage.getItem(key) ?? '{}')
    if ([serverId, profileId, userId].every((id) => typeof id === 'string' && id.length))
      return { serverId, profileId, userId }
  } catch {
    // Without a valid opt-in always start manually.
  }
  return null
}

export function sameTarget(a: StartupTarget | null, b: StartupTarget) {
  return a?.serverId === b.serverId && a.profileId === b.profileId && a.userId === b.userId
}

export function membership(server: ServerSummary, target: StartupTarget) {
  if (server.id !== target.serverId) return
  return server.profileSelection?.memberships.find(
    (m) => m.profileId === target.profileId && m.userId === target.userId,
  )
}

interface Preference {
  preferred: StartupTarget | null
  error: string
  select: (preferred: StartupTarget | null) => void
}

export const useStartupPreference = create<Preference>((set) => ({
  preferred: read(),
  error: '',
  select(preferred) {
    try {
      if (preferred) {
        const { serverId, profileId, userId } = preferred
        localStorage.setItem(key, JSON.stringify({ serverId, profileId, userId }))
      } else localStorage.removeItem(key)
      set({ preferred, error: '' })
    } catch {
      set({ error: 'Couldn’t save the startup preference on this device.' })
    }
  },
}))

// Reconcile only a complete, ordered directory read. The optimistic summary
// inserted by a successful join can still be missing its profile selection.
export function reconcileStartup(servers: ServerSummary[]) {
  const { preferred, select } = useStartupPreference.getState()
  if (preferred && !servers.some((server) => membership(server, preferred))) select(null)
}
