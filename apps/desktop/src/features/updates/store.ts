import { create } from 'zustand'
import {
  checkUpdate,
  installUpdate,
  setUpdateChannel,
  type UpdateStatus,
  type Channel,
} from './api'
import { errorText } from '../chat/api'

type State = {
  status: UpdateStatus | null
  busy: 'check' | 'install' | 'switch' | null
  error: string
}
export const useUpdates = create<State>(() => ({ status: null, busy: null, error: '' }))

export async function checkForUpdate() {
  if (useUpdates.getState().busy) return
  useUpdates.setState({ busy: 'check', error: '' })
  try {
    useUpdates.setState({ status: await checkUpdate() })
  } catch (e) {
    useUpdates.setState({ error: errorText(e), status: null })
  } finally {
    useUpdates.setState({ busy: null })
  }
}
export async function changeChannel(channel: Channel) {
  if (useUpdates.getState().busy) return false
  useUpdates.setState({ busy: 'switch', error: '' })
  try {
    await setUpdateChannel(channel)
    useUpdates.setState({ status: null })
  } catch (e) {
    useUpdates.setState({ error: errorText(e) })
    return false
  } finally {
    useUpdates.setState({ busy: null })
  }
  void checkForUpdate()
  return true
}
export async function installAvailable() {
  const { busy, status } = useUpdates.getState()
  if (busy || !status?.version) return
  useUpdates.setState({ busy: 'install', error: '' })
  try {
    await installUpdate()
  } catch (e) {
    useUpdates.setState({ error: errorText(e) })
  } finally {
    useUpdates.setState({ busy: null })
  }
}
