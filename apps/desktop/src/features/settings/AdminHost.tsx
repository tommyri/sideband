import { useState } from 'react'
import { useAppStore } from '../../store/app-store'
import { useVoiceStore } from '../voice/store'
import { closeAdmin, useAdmin } from './useAdmin'
import { AdminWindow } from './AdminWindow'

export function AdminHost() {
  const open = useAdmin((s) => s.open)
  // Another opening starts with nothing from the previous one.
  const [opened, setOpened] = useState({ open, key: 0 })
  if (opened.open !== open) setOpened({ open, key: opened.key + 1 })
  return open ? <Host key={opened.key} open={open} /> : null
}

function Host({ open }: { open: NonNullable<ReturnType<typeof useAdmin.getState>['open']> }) {
  const server = useAppStore((s) => s.servers.find((item) => item.id === open.server))
  const selected = useAppStore((s) => s.selectedServerId)
  const current = useVoiceStore((s) => s.views[open.server])
  // The shell forgets a server's view when reconnecting stops. Keep the last
  // one to show the open sections; nothing is read or saved with it.
  const [view, setView] = useState(open.view)
  if (current && current !== view) setView(current)
  const [summary, setSummary] = useState(server)
  if (server && server !== summary) setSummary(server)
  if (!summary) return null
  const stale =
    !current ||
    (!!current.stamp && !!summary.stamp && current.stamp.generation < summary.stamp.generation)
  return (
    <AdminWindow
      initial={open.initial}
      summary={summary}
      view={current ?? view}
      online={summary.status.kind === 'connected' && !stale}
      gone={!server}
      elsewhere={selected !== open.selected}
      close={closeAdmin}
    />
  )
}
