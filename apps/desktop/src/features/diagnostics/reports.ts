import type { ExportFile } from '../testing/api'
import { missing, redact } from '../testing/report'
import schema from '../testing/report.schema.json'
import { metrics, report, type History, type Sample, type Snapshot } from './model'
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

function measured(s: Snapshot) {
  return metrics.map(({ read, unit }) => {
    const n = read(s)
    return n === null || !Number.isFinite(n) ? 'unavailable' : Math.round(n) + ' ' + unit
  })
}

function readings(s: Snapshot, span: string) {
  const values = measured(s)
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
    at: at.getTime(),
    now: latest
      ? 'Now: round trip ' +
        measured(latest)[0] +
        '. ' +
        (latest.voice
          ? 'Voice encoder ' + measured(latest)[1] + '. Speaker buffer ' + measured(latest)[2] + '.'
          : 'No voice readings.')
      : offline
        ? 'Now: offline.'
        : 'Now: no connection readings.',
    offline,
    period: null as string | null,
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

const minute = 60_000
// The app keeps 12 hours, so Everything asks for exactly that.
export const ranges = [
  { name: '15 minutes', length: 15 * minute },
  { name: '1 hour', length: 60 * minute },
  { name: '6 hours', length: 6 * 60 * minute },
  { name: 'Everything', length: 12 * 60 * minute },
] as const
export type Range = (typeof ranges)[number]

// Trim the history frozen with this capture. report.json keeps the detailed
// last minute, and everything else comes from the same moment.
export function withHistory(
  capture: Capture,
  history: History,
  range: Range,
  time: ReturnType<typeof timeFormats>,
): Capture {
  const { at } = capture
  const start = at - range.length
  const within = (entry: { atMs: number }) => entry.atMs >= start && entry.atMs <= at
  const events = history.events
    .map((e, i) => ({ ...e, message: redact(e.message), notable: !!history.notable[i] }))
    .filter(within)
  const measurements = history.readings.filter(within)
  const oldest = Math.min(at, ...[...history.events, ...history.readings].map((e) => e.atMs))
  const today = time.shortDay.format(at)
  const stamp = (ms: number) => {
    const day = time.shortDay.format(ms)
    return (day === today ? '' : day + ', ') + time.clock.format(ms)
  }
  const period = stamp(Math.max(start, oldest)) + ' to ' + time.clock.format(at)
  const problems = events.filter((e) => e.notable).slice(-4)
  const log = [
    ...events.map(({ atMs, atSeconds, message }) => ({ kind: 'event', atMs, atSeconds, message })),
    ...measurements.map((m) => ({ kind: 'reading', ...m, connection: redact(m.connection) })),
  ].sort((a, b) => a.atMs - b.atMs)
  return {
    ...capture,
    period,
    coverage:
      (capture.offline ? 'You’re offline. ' : '') +
      ('Your report covers ' + period + '.') +
      // Allow for the time between two readings.
      (oldest > start + minute ? ' There is no earlier history.' : ''),
    summary: [
      'Covers ' + period + '. ' + (problems.length ? 'Latest problems:' : 'No problems recorded.'),
      ...problems.map((e) => stamp(e.atMs) + '   ' + e.message),
      capture.now,
    ].join('\n'),
    hasEvents: log.length > 0,
    files: { ...capture.files, 'diagnostics.log': log.map((e) => JSON.stringify(e)).join('\n') },
  }
}

export function reviewProblem(capture: Capture, note: string, include: boolean) {
  const words = include && note.trim() ? redact(note) : ''
  const { title, details, summary } = capture
  const text = [title, details, summary, ...(words ? ['My note', words] : [])].join('\n')
  return { text, files: { ...capture.files, 'notes.txt': words } }
}
