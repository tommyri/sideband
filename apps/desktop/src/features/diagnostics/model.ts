import { Recorder, preview, type Json } from '../testing/report'
import type { EncoderProbe } from '../stream/api'
// Only Snapshot is eligible for the recorder. Keep identifying data in LocalInfo.
export type LocalInfo = {
  sessionKey: string | null
  serverName: string | null
  room: string | null
  host: string | null
  data: string | null
  cache: string | null
  logs: string | null
  serverNames: string[]
}
export interface Snapshot {
  app: { os: string; arch: string; uptimeSeconds: number }
  connection: {
    status: string
    protocolVersion: number
    reconnects: number
    lastDisconnect: string | null
  } | null
  transport: {
    rttMs: number
    lostPackets: number
    sentPackets: number
    sentDatagrams: number
    receivedDatagrams: number
    sentBytes: number
    receivedBytes: number
    sendBps: number | null
    receiveBps: number | null
    peerSentPackets: number | null
    peerLostPackets: number | null
    congestionWindowBytes: number
    pathMtuBytes: number
    maxDatagramBytes: number | null
  } | null
  voice: {
    rttMs: number
    encoderBitrate: number
    underruns: number
    overruns: number
    processingLatencyMs: number
    processingOverBudget: number
    outputRms: number
    speakers: {
      track: number
      jitterDelayMs: number
      lost: number
      plc: number
      speaking: boolean
    }[]
  } | null
  details: {
    codec: string
    frameMs: number | null
    inputDbfs: number
    talkMode: string
    transmitting: boolean
    muted: boolean
    deafened: boolean
    echoCancellation: boolean
    noiseSuppression: string
    gainControl: boolean
    backend: string | null
    inputRateHz: number | null
    outputRateHz: number | null
    encoderFec: boolean | null
    speakers: { track: number; jitterDelayMs: number; lost: number; late: number; plc: number }[]
    processingStages: {
      stage: string
      backend: string
      frames: number
      lastMs: number
      meanMs: number
      maxMs: number
    }[]
  } | null
  encoderChecks: EncoderProbe[]
  sending: {
    state: string
    source: string
    width: number
    height: number
    encoder: string
    fps: number
    bitrate: number
    targetBitrate: number
    renditions: string
    viewers: number
  } | null
  watching: {
    track: number
    state: string
    backend: string
    fps: number
    bitrate: number
    dropped: number
    decodeErrors: number
    decoded: number
    scheduled: number
    submitted: number
    replaced: number
    lateDrops: number
    firstPictureMs: number | null
    inputSkewMs: number | null
    inputRendition: number | null
    quality: 'auto' | 'dataSaver' | 'preferFull'
    rendition: number
    skewMs: number | null
    popped: boolean
  }[]
  storage: {
    ready: boolean
    dataBytes: number | null
    cacheBytes: number | null
    logBytes: number | null
    serverBytes: (number | null)[]
    databaseBytes: number | null
    attachmentBytes: number | null
  }
  events: { atMs: number; atSeconds: number; message: string }[]
  unavailable: Record<string, string>
}
// What the app recorded in the background, oldest first. `notable` runs
// parallel to `events` and marks problems and their recovery.
export interface History {
  events: Snapshot['events']
  notable: boolean[]
  readings: { atMs: number; connection: string; [counters: string]: unknown }[]
}
export interface Sample {
  at: number
  snapshot: Snapshot
}
export function retain(samples: Sample[], sample: Sample) {
  return [...samples.filter((s) => s.at > sample.at - 60_000), sample].slice(-120)
}
export const metrics = [
  { name: 'Network RTT', unit: 'ms', read: (s: Snapshot) => s.transport?.rttMs ?? null },
  {
    name: 'Encoder bitrate',
    unit: 'kbps',
    read: (s: Snapshot) => (s.voice ? s.voice.encoderBitrate / 1000 : null),
  },
  {
    name: 'Speaker buffer',
    unit: 'ms',
    read: (s: Snapshot) =>
      s.details?.speakers.length
        ? Math.max(...s.details.speakers.map((p) => p.jitterDelayMs))
        : null,
  },
] as const
// Break paths across unavailable samples and delayed polls; never bridge a disconnect.
export function graphPaths(samples: Sample[], read: (s: Snapshot) => number | null, now: number) {
  const maximum = Math.max(1, ...samples.map((s) => read(s.snapshot) ?? 0))
  const paths: string[] = []
  let path = ''
  let previous = -Infinity
  for (const sample of samples) {
    const value = read(sample.snapshot)
    if (value === null || !Number.isFinite(value)) {
      if (path) paths.push(path)
      path = ''
      continue
    }
    if (sample.at - previous > 1500 && path) {
      paths.push(path)
      path = ''
    }
    const x = Math.max(0, Math.min(600, (sample.at - (now - 60000)) / 100))
    const y = 100 - (value / maximum) * 90
    path += `${path ? ' L' : 'M'}${x.toFixed(1)},${y.toFixed(1)}`
    previous = sample.at
  }
  if (path) paths.push(path)
  return { paths, maximum }
}
export function report(build: Json, context: Json, samples: Sample[], now = performance.now()) {
  const r = new Recorder('diagnostics', build, context, samples[0]?.at ?? now)
  r.run.startedAt = new Date(Date.now() - (now - (samples[0]?.at ?? now))).toISOString()
  for (const { at, snapshot } of samples) {
    // Keep useful aggregate timelines within the T-076 per-event size cap.
    r.add(
      'diagnostics-sample',
      {
        transport: snapshot.transport,
        sending: snapshot.sending,
        watching: snapshot.watching.slice(0, 4),
        voice: snapshot.voice
          ? { ...snapshot.voice, speakers: snapshot.voice.speakers.slice(0, 16) }
          : null,
      } as Json,
      at,
    )
    // Up to eight shares plus voice counters can exceed the recorder's
    // per-event limit. Keep the remaining players at the same timestamp.
    if (snapshot.watching.length > 4)
      r.add('diagnostics-viewers', { watching: snapshot.watching.slice(4) } as Json, at)
  }
  r.finish({
    latest: samples.at(-1)?.snapshot ?? null,
    windowMs: 60000,
    sampleIntervalMs: 500,
    origin:
      'Transport from live Quinn path; voice from shared core stats; collection only while diagnostics is open',
    loss: 'Cumulative packet/frame counters, not a percentage; resets on reconnect or stream reopen',
    stages:
      'Measured software processing time per 10 ms frame, not total process CPU; Apple system stage CPU unavailable',
  } as Json)
  const result = preview(r.run) as Record<string, Json> & {
    endedAt: string
    finalContext: { latest: Snapshot | null }
  }
  result.measurementNotes = {
    ...(result.measurementNotes as Record<string, Json>),
    origin:
      'On-demand live Quinn path and shared voice-worker snapshots, polled about every 500 ms',
    missingStats: samples.some((s) => s.snapshot.voice !== null)
      ? null
      : 'No voice statistics observed during this diagnostics window',
  }
  return result
}
