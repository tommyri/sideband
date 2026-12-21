import { useEffect } from 'react'
import { Settings } from 'lucide-react'
import { openSettings } from './navigation'
import { useUpdates, checkForUpdate } from '../updates/store'

export const CHECK_INTERVAL = 6 * 60 * 60 * 1000

export function SettingsButton() {
  const version = useUpdates((s) => s.status?.version)
  const ready = useUpdates((s) => s.status?.ready)
  useEffect(() => {
    const startup = setTimeout(() => void checkForUpdate(), 0)
    const timer = setInterval(() => void checkForUpdate(), CHECK_INTERVAL)
    return () => {
      clearTimeout(startup)
      clearInterval(timer)
    }
  }, [])
  const update = version
    ? ready
      ? `Update ready to install: ${version}`
      : `Update available: ${version}`
    : undefined
  return (
    <>
      <span className="sr-only" aria-live="polite">
        {update}
      </span>
      <button
        className="dock-settings"
        aria-label="Settings"
        aria-description={update}
        title={update ? 'Settings · ' + update : 'Settings'}
        onClick={(event) => {
          event.currentTarget.focus()
          openSettings('notifications')
        }}
      >
        <Settings size={20} />
        {update && <span className="update-indicator" aria-hidden="true" />}
      </button>
    </>
  )
}
