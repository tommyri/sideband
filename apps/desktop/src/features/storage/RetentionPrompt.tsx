import { useEffect, useState } from 'react'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import type { ServerView } from '../../lib/generated/ServerView'
import { getUploadStorage, type Overview } from './api'
import { StorageDialog } from './StorageDialog'

// Dismissing the one-time upgrade prompt is a device preference. Only an
// explicit save in Retention can change the policy for the whole server.
const seen = new Set<string>()
export function RetentionPrompt({ server, view }: { server: ServerSummary; view: ServerView }) {
  const key = 'sideband.retention.' + server.id + '.' + view.ownUserId
  const [initial, setInitial] = useState<Overview>()
  useEffect(() => {
    if (seen.has(key)) return
    try {
      if (localStorage.getItem(key)) return
    } catch {
      /* Keep the session marker when device storage is unavailable. */
    }
    let active = true
    const check = () => {
      if (document.querySelector('dialog[open]')) return
      document.removeEventListener('close', check, true)
      void getUploadStorage(server.id).then(
        (snapshot) => {
          if (!active) return
          if (snapshot.policy.needsChoice) {
            if (document.querySelector('dialog[open]')) {
              document.addEventListener('close', check, true)
              return
            }
            setInitial(snapshot)
          }
          seen.add(key)
          try {
            localStorage.setItem(key, '1')
          } catch {
            /* Already recorded for this session. */
          }
        },
        () => {
          /* A failed check can retry on the next connection. */
        },
      )
    }
    document.addEventListener('close', check, true)
    check()
    return () => {
      active = false
      document.removeEventListener('close', check, true)
    }
  }, [key, server.id])
  return initial ? (
    <StorageDialog
      server={server}
      view={view}
      initial={initial}
      close={() => setInitial(undefined)}
    />
  ) : null
}
