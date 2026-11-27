import { create } from 'zustand'
import {
  checkUpdate,
  getUpdateChannel,
  installUpdate,
  setUpdateChannel,
  type UpdateStatus,
  type Channel,
} from './api'
import { errorText } from '../chat/api'

type State = {
  channel: Channel | null
  status: UpdateStatus | null
  busy: 'check' | 'install' | 'switch' | null
  error: string
}
export const useUpdates = create<State>(() => ({
  channel: null,
  status: null,
  busy: null,
  error: '',
}))
let checkGeneration = 0

export async function loadChannel() {
  if (useUpdates.getState().channel !== null) return
  const channel = await getUpdateChannel()
  if (useUpdates.getState().channel === null) useUpdates.setState({ channel })
}

export async function checkForUpdate() {
  if (useUpdates.getState().busy) return
  const generation = ++checkGeneration
  useUpdates.setState({ busy: 'check', error: '', status: null })
  try {
    const status = await checkUpdate()
    if (generation === checkGeneration) useUpdates.setState({ status, busy: null })
  } catch (e) {
    if (generation === checkGeneration) useUpdates.setState({ error: errorText(e), busy: null })
  }
}
export async function changeChannel(channel: Channel) {
  const { busy } = useUpdates.getState()
  if (busy === 'switch' || busy === 'install') return false
  ++checkGeneration
  useUpdates.setState({ busy: 'switch', error: '', status: null })
  try {
    await setUpdateChannel(channel)
    useUpdates.setState({ channel, busy: null })
  } catch (e) {
    useUpdates.setState({ error: errorText(e), busy: null })
    return false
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
