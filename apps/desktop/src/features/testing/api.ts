import { invokeBridge } from '../../lib/tauri'

export interface ExportFile {
  name: string
  bytes: number[]
}
export type BuildIdentity = {
  schemaVersion: number
  channel: string
  version: string
  commit: string
  dirty: boolean
  target: string
  origin: string
  profile: string
}
export const buildIdentity = () => invokeBridge<BuildIdentity>('test_build_identity')
/** Writes a ZIP to the Downloads folder and returns its path. */
export const exportTestReport = (
  files: ExportFile[],
  consent: boolean,
  includeRecording: boolean,
) => invokeBridge<string>('export_test_report', { files, consent, includeRecording })
