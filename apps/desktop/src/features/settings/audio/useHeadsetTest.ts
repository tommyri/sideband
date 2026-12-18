import { useCallback, useEffect, useRef, useState } from 'react'
import {
  audioError,
  stopAudioTest,
  testAudio,
  type AudioPreferences,
  type DeviceKind,
} from './store'

export const noSignal = 'No sound yet. Check the mute switch or choose another microphone.'
export const disconnected = 'Test stopped. Reconnect the headset or select another microphone.'
export const noOutput = 'Device unavailable. Reconnect it or choose another output.'
export const denied = 'Allow microphone access in system settings, then try again.'
const stopped = 'Test stopped. Your microphone is off.'
export const signalFloor = -60

type Feedback = { text: string; alert?: boolean }
type Run = { stopping?: Promise<void> }

function issue(kind: DeviceKind, error: unknown): Feedback {
  const code = error && typeof error === 'object' && 'code' in error ? error.code : null
  if (code === 'audio_test_stopped') return { text: kind === 'input' ? stopped : '' }
  if (code === 'microphone_denied') return { text: denied, alert: true }
  if (code === 'audio_device_unavailable')
    return { text: kind === 'input' ? disconnected : noOutput, alert: true }
  return { text: audioError(error), alert: true }
}

export function useHeadsetTest() {
  const current = useRef<Run | null>(null)
  const [testing, setTesting] = useState<DeviceKind | null>(null)
  const [feedback, setFeedback] = useState<Partial<Record<DeviceKind, Feedback>>>({})

  useEffect(
    () => () => {
      const run = current.current
      current.current = null
      if (run && !run.stopping) void stopAudioTest().catch(() => {})
    },
    [],
  )

  const stop = useCallback(() => {
    const run = current.current
    if (!run) return
    // Device changes and Apply may race a manual stop. Wait for the same release.
    run.stopping ??= stopAudioTest().catch((error) => {
      run.stopping = undefined
      throw error
    })
    return run.stopping
  }, [])

  async function start(kind: DeviceKind, choices: AudioPreferences) {
    if (current.current) return
    const run: Run = {}
    current.current = run
    setTesting(kind)
    setFeedback((prev) => ({ ...prev, [kind]: undefined }))
    let result: Feedback
    try {
      const peak = await testAudio(choices, kind === 'input' ? 'meter' : 'output')
      if (kind === 'output')
        result = { text: 'Did you hear it? If not, try another output device.' }
      else result = peak > signalFloor ? { text: stopped } : { text: noSignal, alert: true }
    } catch (error) {
      result = issue(kind, error)
    }
    if (current.current !== run) return
    current.current = null
    setTesting(null)
    setFeedback((prev) => ({ ...prev, [kind]: result }))
  }
  return { testing, start, stop, feedback, clear: () => setFeedback({}) }
}
