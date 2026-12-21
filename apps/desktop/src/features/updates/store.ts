import { create } from 'zustand'
import {
  checkUpdate,
  downloadUpdate,
  getUpdateChannel,
  installUpdate,
  setUpdateChannel,
  type UpdateStatus,
  type UpdateCall,
  type Channel,
} from './api'
import { errorText } from '../chat/api'
import { refreshVoice } from '../voice/store'
import { forgetReturn, rememberReturn } from './returnToVoice'

type State = {
  channel: Channel | null
  status: UpdateStatus | null
  busy: 'check' | 'download' | 'install' | 'switch' | null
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

export async function checkForUpdate(manual = false) {
  const { busy, status } = useUpdates.getState()
  if (busy || (status?.ready && !manual)) return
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
  if (busy && busy !== 'check') return false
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
// A call downloads in the background and always waits for a separate restart.
// Outside voice keep the existing single explicit install action.
export async function updateAvailable(call: UpdateCall | null) {
  const { busy, status } = useUpdates.getState()
  if (busy || !status?.version) return
  const { version } = status
  if (!status.ready) {
    useUpdates.setState({ busy: call ? 'download' : 'install', error: '' })
    try {
      await downloadUpdate(version)
    } catch (e) {
      useUpdates.setState({ busy: null, error: errorText(e) })
      return
    }
    useUpdates.setState({ status: { ...status, ready: true }, busy: call ? null : 'install' })
    if (call) return
  }
  useUpdates.setState({ busy: 'install', error: '' })
  try {
    if (call) rememberReturn(call, version)
    await installUpdate(version, call)
  } catch (e) {
    if (call) {
      forgetReturn()
      await refreshVoice(call.serverId)
    }
    useUpdates.setState({ error: errorText(e) })
  } finally {
    useUpdates.setState({ busy: null })
  }
}
