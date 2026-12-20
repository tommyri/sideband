import { expect, it } from 'vitest'
import { graphPaths, metrics, report, retain, type Sample } from './model'
import { fixture } from './fixture'
it('reports the last encoder check even when no share could start', () => {
  const encoderChecks = [
    { preset: '720p30', backend: 'hardware', result: 'timeout', elapsedMs: 2001 },
    { preset: '720p30', backend: 'software', result: 'failed', elapsedMs: 15 },
  ] satisfies Sample['snapshot']['encoderChecks']
  const snapshot = { ...fixture, encoderChecks, sending: null }
  const result = report({}, {}, [{ at: 0, snapshot }], 500)
  expect(result.finalContext.latest?.encoderChecks).toEqual(encoderChecks)
})
it('bounds graphs by both time and sample count', () => {
  let samples: Sample[] = []
  for (let i = 0; i < 140; i++) samples = retain(samples, { at: i * 500, snapshot: fixture })
  expect(samples).toHaveLength(120)
  samples = retain(samples, { at: 200000, snapshot: fixture })
  expect(samples).toHaveLength(1)
})
it('retains playback timing for all eight shares alongside a busy voice room', () => {
  const watching = Array.from({ length: 8 }, (_, track) => ({
    track,
    state: 'playing',
    backend: 'mediafoundation',
    fps: 56,
    bitrate: 8000000,
    dropped: 3181,
    decodeErrors: 0,
    decoded: 4000,
    scheduled: 819,
    submitted: 818,
    replaced: 3000,
    lateDrops: 181,
    firstPictureMs: 85,
    inputSkewMs: 90,
    inputRendition: 0,
    quality: 'auto' as const,
    rendition: 0,
    skewMs: 30,
    popped: false,
  }))
  const speakers = Array.from({ length: 16 }, (_, track) => ({
    track,
    jitterDelayMs: 40,
    lost: 0,
    plc: 0,
    speaking: false,
  }))
  const voice = { ...fixture.voice!, speakers }
  const snapshot = { ...fixture, watching, voice }
  const result = report({}, {}, [{ at: 0, snapshot }], 500)
  expect(result.events).toMatchObject([
    { offsetMs: 0, data: { watching: watching.slice(0, 4), voice } },
    { offsetMs: 0, data: { watching: watching.slice(4) } },
  ])
})
it('breaks graphs at unavailable data and delayed polls', () => {
  const gap = { ...fixture, transport: null }
  const samples = [
    { at: 100, snapshot: fixture },
    { at: 600, snapshot: gap },
    { at: 1100, snapshot: fixture },
    { at: 5000, snapshot: fixture },
  ]
  expect(graphPaths(samples, metrics[0].read, 5000).paths).toHaveLength(3)
  expect(metrics[1].read(fixture)).toBe(32)
  expect(metrics[2].read(fixture)).toBeNull()
})
it('exports the shared schema, redaction, no recordings and truthful missing latency', () => {
  const value = report(
    { commit: 'test', origin: 'password=seed-password token=seed-token invite=seed-invite' },
    { devices: [{ name: 'Private device' }], audio: { input: 'private' } },
    [{ at: 10, snapshot: fixture }],
    20,
  ) as Record<string, unknown>
  const text = JSON.stringify(value)
  for (const secret of [
    'seed-password',
    'seed-token',
    'seed-invite',
    'Private device',
    '"private"',
  ])
    expect(text).not.toContain(secret)
  expect(value.testId).toBe('diagnostics')
  expect(value.measurementNotes).toMatchObject({ missingStats: null })
  expect(value.acousticResult).toMatchObject({ value: null })
  expect(value.recording).toMatchObject({ included: false, capturedByApp: false })
  expect(value.steps).toEqual([expect.objectContaining({ outcome: 'not-run' })])
})
