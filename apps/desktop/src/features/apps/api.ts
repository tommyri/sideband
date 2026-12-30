// The apps on a server, through native code (#87, #243).
import type { PictureText } from '../../lib/generated/PictureText'
import type { AppChangeInput } from '../../lib/generated/AppChangeInput'
import type { AppFoundView } from '../../lib/generated/AppFoundView'
import type { AppsPayload } from '../../lib/generated/AppsPayload'
import type { AppRole } from '../../lib/generated/AppRole'
import { invokeBridge, isTauri, sendFile } from '../../lib/tauri'

export async function onAppsEvent(heard: (payload: AppsPayload) => void): Promise<() => void> {
  if (!isTauri()) return () => {}
  const { listen } = await import('@tauri-apps/api/event')
  return listen<AppsPayload>('ss://apps', ({ payload }) => heard(payload))
}

/** Those an app can be for, the highest first. */
export const appRoles = (serverId: string) => invokeBridge<AppRole[]>('app_roles', { serverId })
export const watchApps = (serverId: string) => invokeBridge<void>('watch_apps', { serverId })
/** The text in a picture. It is read on this computer, and the picture goes nowhere. */
export const readPicture = async (file: Blob) =>
  sendFile<PictureText[]>('read_picture', new Uint8Array(await file.arrayBuffer()))

/** Without `round`, the one that is open, also when the next one starts. */
export const watchApp = (
  serverId: string,
  appId: string,
  watchId: number,
  round: string | null = null,
) => invokeBridge<void>('watch_app', { serverId, appId, watchId, round })
export const unwatchApp = (serverId: string, watchId: number) =>
  invokeBridge<void>('unwatch_app', { serverId, watchId })
export const changeApp = (
  serverId: string,
  appId: string,
  round: string | null,
  changes: AppChangeInput[],
) => invokeBridge<void>('change_app', { serverId, appId, round, changes })
export const appFile = (serverId: string, appId: string, hash: string) =>
  invokeBridge<string>('app_file', { serverId, appId, hash })

/** `null` is everyone. */
export type Roles = string[] | null
/** What someone who manages apps chooses for one. */
export interface Choices {
  roles: Roles
  /** The channel that gets its posts, or `null` for none. */
  channel: string | null
}
export const setAppAccess = (serverId: string, appId: string, revision: number, choices: Choices) =>
  invokeBridge<void>('set_app_access', { serverId, appId, revision, ...choices })
export const removeApp = (serverId: string, appId: string) =>
  invokeBridge<void>('remove_app', { serverId, appId })
export const restoreApp = (serverId: string, appId: string) =>
  invokeBridge<void>('restore_app', { serverId, appId })
export const deleteApp = (serverId: string, appId: string) =>
  invokeBridge<void>('delete_app', { serverId, appId })
/** With `appId`, whether the file can update that app. */
export const checkAppFile = (serverId: string, appId: string | null, file: string) =>
  invokeBridge<AppFoundView>('check_app_file', { serverId, appId, file })
export const installApp = (serverId: string, file: string, choices: Choices) =>
  invokeBridge<string>('install_app', { serverId, file, ...choices })
export const updateApp = (serverId: string, appId: string, revision: number, file: string) =>
  invokeBridge<void>('update_app', { serverId, appId, revision, file })
