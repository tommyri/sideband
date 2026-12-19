import { invokeBridge } from '../../lib/tauri'
import { refreshServers } from '../../store/app-store'

export type PasswordInput = { serverPassword: string; rememberPassword: boolean }
export type PasswordProblem = 'required' | 'stale' | 'incorrect'

export function passwordProblem(code?: string, typed = false): PasswordProblem | undefined {
  if (code === 'server_12') return 'required'
  if (code === 'server_13') return typed ? 'incorrect' : 'stale'
}

export async function forgetServerPassword(serverId: string, profileId: string) {
  await invokeBridge('forget_server_password', { serverId, profileId })
  await refreshServers()
}
