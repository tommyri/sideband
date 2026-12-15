import { getCurrentWindow } from '@tauri-apps/api/window'
import { showToast } from '../../components/toast-store'
import { invokeBridge, isTauri } from '../../lib/tauri'
import type { LocalInfo, Snapshot } from './model'

export const readDiagnostics = () =>
  invokeBridge<{ snapshot: Snapshot; local: LocalInfo }>('diagnostics_snapshot')

export const openDiagnosticsFolder = (folder: 'data' | 'cache' | 'logs') =>
  invokeBridge<void>('open_diagnostics_folder', { folder })

export const openDiagnostics = () => {
  void invokeBridge<void>('open_diagnostics').catch(() => showToast('Could not open Diagnostics.'))
}

export const isDiagnosticsWindow = () =>
  location.hash === '#diagnostics' && isTauri() && getCurrentWindow().label === 'diagnostics'

export const selectDiagnosticsServer = (serverId: string | null) =>
  invokeBridge<void>('diagnostics_selection', { serverId })
