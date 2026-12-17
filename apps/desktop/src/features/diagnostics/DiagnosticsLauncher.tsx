import { useEffect } from 'react'
import { useAppStore } from '../../store/app-store'
import { openDiagnostics, selectDiagnosticsServer } from './api'

export function DiagnosticsLauncher() {
  const serverId = useAppStore((s) => s.selectedServerId)
  useEffect(() => {
    void selectDiagnosticsServer(serverId).catch(() =>
      console.warn('Could not update the diagnostics selection.'),
    )
  }, [serverId])
  useEffect(() => {
    function shortcut(e: KeyboardEvent) {
      if (document.querySelector('[data-binding-capture="true"]')) return
      if (e.ctrlKey && e.shiftKey && !e.altKey && !e.metaKey && e.code === 'KeyD' && !e.repeat) {
        e.preventDefault()
        openDiagnostics()
      }
    }
    window.addEventListener('keydown', shortcut, true)
    return () => window.removeEventListener('keydown', shortcut, true)
  }, [])
  return null
}
