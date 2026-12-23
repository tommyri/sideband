import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { showToast } from '../../components/toast-store'
import { invokeBridge, isTauri } from '../../lib/tauri'
import type { ExportFile } from '../testing/api'
import type { History, LocalInfo, Snapshot } from './model'

export const readDiagnostics = () =>
  invokeBridge<{ snapshot: Snapshot; local: LocalInfo }>('diagnostics_snapshot')

export const readHistory = () => invokeBridge<History>('diagnostics_history')

export const openDiagnosticsFolder = (folder: 'data' | 'cache' | 'logs') =>
  invokeBridge<void>('open_diagnostics_folder', { folder })

export const openDiagnostics = () => {
  void invokeBridge<void>('open_diagnostics').catch(() => showToast('Could not open Diagnostics.'))
}

export const openedForReport = () => location.hash === '#diagnostics/report'
export const isDiagnosticsWindow = () =>
  (location.hash === '#diagnostics' || openedForReport()) &&
  isTauri() &&
  getCurrentWindow().label === 'diagnostics'

export function openProblemReport() {
  void invokeBridge<void>('open_problem_report').catch(() =>
    showToast('Could not open Diagnostics.'),
  )
}

export const saveProblemReport = (files: ExportFile[]) =>
  invokeBridge<boolean>('save_problem_report', { files })

export const finishProblemReport = () => invokeBridge<void>('finish_problem_report')

// Drain a pending Help request *after* the listener is installed, including
// one made while the existing Diagnostics webview was still starting.
export function onProblemRequest(start: () => void) {
  if (!isDiagnosticsWindow()) return
  if (openedForReport()) history.replaceState(null, '', '#diagnostics')
  let disposed = false
  async function receive() {
    if (disposed) return
    const requested = await invokeBridge<boolean>('take_problem_request').catch(() => false)
    if (!disposed && requested) start()
  }
  const listening = listen('report-problem', receive)
  void listening.then(receive).catch(() => console.warn('Could not listen for problem reports.'))
  return () => {
    disposed = true
    void listening.then((stop) => stop()).catch(() => {})
  }
}

export const selectDiagnosticsServer = (serverId: string | null) =>
  invokeBridge<void>('diagnostics_selection', { serverId })
