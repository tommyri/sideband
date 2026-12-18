import type { ExportFile } from '../testing/api'
import { missing, redact } from '../testing/report'
import schema from '../testing/report.schema.json'
import { metrics, report, type Sample, type Snapshot } from './model'
import type { SystemInfo } from './useDiagnostics'
import type { timeFormats } from '../display/time'

// Keep local names, paths, device identities and shortcut bindings out of both exports.
export function freeze(info: SystemInfo, samples: Sample[]) {
  const { build, input, audio } = info
  const prefs = audio?.preferences
  return report(
    build ?? missing('Build information unavailable'),
    {
      shortcuts: input
        ? {
            running: input.running,
            suspended: input.suspended,
            systemBinding: input.systemBinding,
            backend: input.backend ?? null,
          }
        : missing('Input unavailable'),
      audio: prefs
        ? {
            mode: prefs.mode,
            threshold: prefs.threshold,
            gain: prefs.gain,
            noise: prefs.noise,
            echo: prefs.echo,
            jitterMin: prefs.jitterMin,
            jitterMax: prefs.jitterMax,
          }
        : missing('Audio settings unavailable'),
    },
    samples,
  )
}

const schemaText = JSON.stringify(schema, null, 2)
export const noteLimit = schema.properties.notes.maxLength

// The same strings drive file inspection and ZIP encoding. In particular
// the log comes from the redacted snapshot, never from the live event list.
export function archive(bundle: ReturnType<typeof report>) {
  return {
    'report.json': JSON.stringify(bundle, null, 2),
    'schema.json': schemaText,
    'diagnostics.log': JSON.stringify(bundle.finalContext.latest?.events ?? []),
    'notes.txt': '',
  }
}

export type ReportFile = keyof ReturnType<typeof archive>
export function asFiles(files: ReturnType<typeof archive>): ExportFile[] {
  const encoder = new TextEncoder()
  return Object.entries(files).map(([name, text]) => ({
    name,
    bytes: Array.from(encoder.encode(text)),
  }))
}

function system(app?: Snapshot['app']) {
  if (!app) return 'Unknown system'
  const os = { windows: 'Windows', linux: 'Linux', macos: 'macOS' }[app.os.toLowerCase()]
  const arch = { x86_64: 'x64', aarch64: 'Arm64', x64: 'x64', arm64: 'Arm64' }[
    app.arch.toLowerCase()
  ]
  return [os ?? 'Unknown system', arch].filter(Boolean).join(' ')
}

function readings(s: Snapshot, span: string) {
  const values = metrics.map(({ read, unit }) => {
    const n = read(s)
    return n === null || !Number.isFinite(n) ? 'unavailable' : Math.round(n) + ' ' + unit
  })
  const sharing = s.sending?.source === 'Window' ? 'Sharing one window.' : 'Sharing one screen.'
  const watching =
    'Watching ' + s.watching.length + (s.watching.length === 1 ? ' share.' : ' shares.')
  return [
    span + ' Round trip ' + values[0] + '.',
    s.voice
      ? 'Voice encoder ' + values[1] + '. Speaker buffer ' + values[2] + '.'
      : 'No voice readings.',
    s.sending || s.watching.length
      ? [s.sending && sharing, s.watching.length && watching].filter(Boolean).join(' ')
      : 'No active screen shares.',
  ].join('\n')
}

// Take only contiguous readings from this connection. The native event
// list is app-wide, so also trim it to the same observed time window.
function windowSamples(samples: Sample[]) {
  const now = performance.now()
  let first = samples.length
  while (first > 0) {
    const sample = samples[first - 1]!
    if (sample.snapshot.connection?.status !== 'Connected' || now - sample.at > 60000) break
    first--
  }
  const kept = samples.slice(first)
  const latest = kept.at(-1)
  if (latest) {
    const end = Date.now()
    const start = end - (now - kept[0]!.at)
    const events = latest.snapshot.events.filter((e) => e.atMs >= start && e.atMs <= end)
    kept[kept.length - 1] = { at: latest.at, snapshot: { ...latest.snapshot, events } }
  }
  return kept
}

export function captureProblem(
  info: SystemInfo,
  samples: Sample[],
  time: ReturnType<typeof timeFormats>,
) {
  const kept = windowSamples(samples)
  const app = samples.at(-1)?.snapshot.app
  const { build } = info
  const identity = {
    schemaVersion: build?.schemaVersion ?? 1,
    version: build?.version ?? 'unknown',
    commit: build?.commit ?? 'unknown',
    channel: build?.channel ?? 'unknown',
    profile: build?.profile ?? 'unknown',
    target: build?.target ?? 'unknown',
    origin: build?.origin ?? 'unknown',
    dirty: build?.dirty ?? true,
  }
  const bundle = kept.length
    ? freeze({ ...info, build: identity }, kept)
    : report(identity, { system: system(app) }, [])
  const at = new Date(bundle.endedAt)
  const latest = bundle.finalContext.latest
  const elapsed =
    kept.length > 1 ? Math.max(1, Math.round((kept.at(-1)!.at - kept[0]!.at) / 1000)) : 0
  const interval = elapsed + (elapsed === 1 ? ' second' : ' seconds')
  const offline = !samples.at(-1)?.snapshot.connection && !!app
  const coverage = !latest
    ? offline
      ? 'You’re offline. There are no connection readings to include.'
      : 'No connection readings were available.'
    : elapsed
      ? 'Your report covers the last ' + interval + ' of this connection.'
      : 'Your report includes one reading from this connection.'
  const summary = latest
    ? readings(latest, elapsed ? 'Readings over ' + interval + '.' : 'One connection reading.')
    : (offline ? 'Offline. ' : '') + 'No connection readings were available.'
  const version = /^\d+\.\d+\.\d+(?:-[a-zA-Z0-9.-]+)?$/.test(identity.version)
    ? identity.version
    : 'Unknown version'
  const revision = /^[a-f0-9]{7,40}$/i.test(identity.commit)
    ? identity.commit.slice(0, 7)
    : 'Unknown revision'
  const details = [time.expiry.format(at), version, revision, system(app)].join('    ·    ')
  return {
    title: 'Sideband problem report',
    captured: time.clock.format(at),
    details,
    summary,
    coverage,
    connected: latest !== null,
    hasEvents: !!latest?.events.length,
    files: archive(bundle),
  }
}

export type Capture = ReturnType<typeof captureProblem>

export function reviewProblem(capture: Capture, note: string, include: boolean) {
  const words = include && note.trim() ? redact(note) : ''
  const { title, details, summary } = capture
  const text = [title, details, summary, ...(words ? ['My note', words] : [])].join('\n')
  return { text, files: { ...capture.files, 'notes.txt': words } }
}
