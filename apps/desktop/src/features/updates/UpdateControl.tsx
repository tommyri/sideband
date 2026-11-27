import { useEffect } from 'react'
import { Download } from 'lucide-react'
import { openSettings } from '../settings/navigation'
import { useUpdates, checkForUpdate } from './store'
export const CHECK_INTERVAL = 6 * 60 * 60 * 1000
export function UpdateControl() {
  const version = useUpdates((s) => s.status?.version)
  useEffect(() => {
    const startup = setTimeout(() => void checkForUpdate(), 0)
    const timer = setInterval(() => void checkForUpdate(), CHECK_INTERVAL)
    return () => {
      clearTimeout(startup)
      clearInterval(timer)
    }
  }, [])
  const label = version ? `Update available: ${version}` : 'App updates'
  return (
    <button
      className="server-button"
      aria-label={label}
      title={label}
      onClick={(event) => {
        event.currentTarget.focus()
        openSettings('updates')
      }}
    >
      <Download size={20} />
      {version && <span aria-hidden="true">•</span>}
    </button>
  )
}
