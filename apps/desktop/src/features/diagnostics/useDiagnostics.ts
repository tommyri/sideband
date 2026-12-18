import { useEffect, useState } from 'react'
import { buildIdentity, type BuildIdentity } from '../testing/api'
import { environment, type AudioEnvironment } from '../settings/audio/store'
import { refreshShortcuts, type Snapshot as Input } from '../settings/shortcuts/store'
import { readDiagnostics } from './api'
import { retain, type LocalInfo, type Sample } from './model'

export type Session = { local: LocalInfo; samples: Sample[] }

// Schedule from the end of each read to keep at most one request in flight.
// Expensive device enumeration must not delay live counters.
function usePoll<T>(read: () => Promise<T>, delay: number) {
  const [value, setValue] = useState<T | null>(null)
  useEffect(() => {
    let disposed = false
    let timer: ReturnType<typeof setTimeout>
    async function poll() {
      const next = await read().catch(() => null)
      if (disposed) return
      setValue(next)
      timer = setTimeout(() => void poll(), delay)
    }
    void poll()
    return () => {
      disposed = true
      clearTimeout(timer)
    }
  }, [read, delay])
  return value
}

export type SystemInfo = {
  build: BuildIdentity | null
  audio: AudioEnvironment | null
  input: Input | null
}

export function useDiagnostics() {
  const [build, setBuild] = useState<BuildIdentity | null>(null)
  const audio = usePoll(environment, 10000)
  const input = usePoll(refreshShortcuts, 900)
  const [session, setSession] = useState<Session | null>()
  useEffect(() => {
    let disposed = false
    let timer: ReturnType<typeof setTimeout>
    // A cold Help request should freeze the *first* reading even when
    // the local build identity arrives more slowly than that reading.
    async function sample(initialBuild?: Promise<BuildIdentity | null>) {
      const value = await readDiagnostics().catch(() => null)
      const at = performance.now()
      const build = initialBuild && (await initialBuild)
      if (disposed) return
      if (build !== undefined) setBuild(build)
      if (value) {
        const { local, snapshot } = value
        setSession((old) => ({
          local,
          samples: retain(old && old.local.sessionKey === local.sessionKey ? old.samples : [], {
            at,
            snapshot,
          }),
        }))
      } else setSession(null)
      timer = setTimeout(() => void sample(), 500)
    }
    void sample(buildIdentity().catch(() => null))
    return () => {
      disposed = true
      clearTimeout(timer)
    }
  }, [])
  return { session, info: { build, audio, input } }
}
