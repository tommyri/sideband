import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { invokeBridge } from '../../lib/tauri'
import { useDisplay } from '../display/preferences'
import type { ExportFile } from '../testing/api'
import { DiagnosticsPanel } from './DiagnosticsPanel'
import { fixture, local } from './fixture'
import type { History, LocalInfo, Snapshot } from './model'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => true }))
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ label: 'diagnostics' }) }))
let request: () => Promise<void>
const unlisten = vi.fn()
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (name: string, callback: typeof request) => {
    if (name === 'report-problem') request = callback
    return unlisten
  },
}))

let reading: { snapshot: Snapshot; local: LocalInfo } | null
let requested: boolean
let recorded: History | null
let build: Promise<unknown>
const save = vi.fn<(files: ExportFile[]) => Promise<boolean>>()
const writeText = vi.fn<(text: string) => Promise<void>>()
const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
const description = () => screen.getByRole('textbox', { name: 'What happened?' })
const consent = () => screen.getByRole('checkbox', { name: /Include my note/ })
const copyRegion = () => screen.getByRole('region', { name: 'Text to copy' })
const escape = () => fireEvent.keyDown(document.activeElement!, { key: 'Escape' })
const tick = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms))

beforeEach(() => {
  history.replaceState(null, '', '#diagnostics')
  vi.useFakeTimers()
  requested = false
  recorded = null
  build = Promise.resolve({ version: '0.1.3', commit: '3ecee3b', private: 'private-build-field' })
  reading = { snapshot: fixture, local }
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } })
  writeText.mockResolvedValue(undefined)
  save.mockResolvedValue(true)
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    switch (command) {
      case 'take_problem_request': {
        const pending = requested
        requested = false
        return pending
      }
      case 'finish_problem_report':
        return
      case 'diagnostics_snapshot':
        return reading
      case 'diagnostics_history':
        if (!recorded) throw new Error('History unavailable')
        return recorded
      case 'test_build_identity':
        return build
      case 'audio_environment':
        return { preferences: { input: 'secret-mic' }, devices: [{ name: 'Private microphone' }] }
      case 'input_snapshot':
        return { labels: ['secret-input'], error: 'sensitive input text' }
      case 'save_problem_report':
        return save(args?.files as ExportFile[])
      default:
        throw new Error('Unexpected invocation ' + command)
    }
  })
})
afterEach(() => {
  cleanup()
  history.replaceState(null, '', '#')
  vi.useRealTimers()
  Reflect.deleteProperty(navigator, 'clipboard')
  vi.clearAllMocks()
})

function offline() {
  reading = {
    local: { ...local, sessionKey: null, serverName: null, room: null },
    snapshot: { ...fixture, connection: null },
  }
}

function extract(index = 0) {
  return Object.fromEntries(
    save.mock.calls[index]![0].map(({ name, bytes }) => [
      name,
      new TextDecoder().decode(new Uint8Array(bytes)),
    ]),
  )
}

it('opens from Help offline with no earlier readings, then discards without exporting', async () => {
  history.replaceState(null, '', '#diagnostics/report')
  offline()
  const panel = render(<DiagnosticsPanel />)
  await tick()
  expect(location.hash).toBe('#diagnostics')
  expect(description()).toHaveFocus()
  expect(consent()).toBeDisabled()
  expect(screen.getByText(/You’re offline/)).toBeVisible()
  fireEvent.change(description(), { target: { value: 'Private words' } })
  click('Review report')
  expect(copyRegion()).toHaveTextContent('Offline. No connection readings')
  expect(copyRegion()).not.toHaveTextContent('Private words')
  click('ZIP contents')
  click('View report.json')
  const preview = screen.getByLabelText('report.json preview')
  const data = JSON.parse(preview.textContent!)
  expect(data.events).toEqual([])
  expect(data.finalContext.latest).toBeNull()
  expect(data.context.system).toBe('macOS Arm64')
  expect(data.notes).toBe('')
  expect(preview).toHaveFocus()
  escape()
  expect(screen.getByRole('button', { name: 'View report.json' })).toHaveFocus()
  click('View notes.txt')
  expect(screen.getByText('Empty file')).toBeVisible()
  click('Back to files')
  escape()
  expect(description()).toHaveValue('Private words')
  escape()
  expect(invokeBridge).toHaveBeenCalledWith('finish_problem_report')
  expect(save).not.toHaveBeenCalled()
  expect(writeText).not.toHaveBeenCalled()
  expect(screen.queryByRole('textbox')).toBeNull()
  panel.unmount()
  await tick()
  expect(unlisten).toHaveBeenCalled()
})

it('keeps the same report through repeated Help requests, failed reads, reconnects and edits', async () => {
  requested = true // requested while the diagnostics listener was being installed
  render(<DiagnosticsPanel />)
  await tick()
  expect(screen.getByText(/includes one reading/)).toBeVisible()
  fireEvent.change(description(), { target: { value: 'A short note' } })
  fireEvent.click(consent())
  click('Review report')
  const text = copyRegion().textContent!
  expect(text).toContain('Round trip 24 ms')
  reading = null
  await tick(500)
  requested = true
  await act(async () => request())
  expect(copyRegion().textContent).toBe(text)
  reading = {
    local: { ...local, serverName: 'Other session', sessionKey: 'new' },
    snapshot: { ...fixture, transport: { ...fixture.transport!, rttMs: 87 } },
  }
  await tick(500)
  expect(copyRegion().textContent).toBe(text)
  click('Save ZIP')
  await tick()
  click('Edit')
  expect(consent()).toBeChecked()
  fireEvent.change(description(), { target: { value: 'Changed text' } })
  expect(consent()).not.toBeChecked()
  click('Review report')
  expect(copyRegion()).not.toHaveTextContent('Changed text')
  click('Save ZIP')
  await tick()
  const original = extract()
  const updated = extract(1)
  expect(original['notes.txt']).toBe('A short note')
  expect(updated['notes.txt']).toBe('')
  expect(original['report.json']).toBe(updated['report.json'])
  expect(JSON.parse(updated['report.json']!).events).toHaveLength(1)
  click('Done')
  expect(screen.getByText('87 ms')).toBeVisible()
  click('Report a problem')
  await tick()
  expect(description()).toHaveValue('')
  click('Review report')
  expect(copyRegion()).toHaveTextContent('Round trip 87 ms')
})

it('shows the exact clipboard text and ZIP files, isolating opted-in words and redacting secrets before review', async () => {
  render(<DiagnosticsPanel />)
  await tick()
  const secret = 'https://private.example/join#Qj5aBXoMRZ0rjx2-D4_Gww'
  reading = {
    local,
    snapshot: {
      ...fixture,
      events: [
        { atMs: Date.now() - 60001, atSeconds: 0, message: 'Older session' },
        { atMs: Date.now() + 250, atSeconds: 1, message: secret },
      ],
    },
  }
  await tick(500)
  click('Report a problem')
  await tick()
  const note = 'The stream froze.\nDetails ' + secret + ' token=secret-token'
  fireEvent.change(description(), { target: { value: note } })
  fireEvent.click(consent())
  click('Review report')
  const preview = copyRegion().textContent!
  expect(preview).toContain('My note\nThe stream froze.\nDetails [redacted URL]')
  expect(preview).not.toContain('secret-token')
  click('Copy text')
  await tick()
  expect(writeText).toHaveBeenCalledWith(preview)
  click('ZIP contents')
  const contents: Record<string, string> = {}
  for (const file of ['report.json', 'schema.json', 'diagnostics.log', 'notes.txt']) {
    click('View ' + file)
    contents[file] = screen.getByLabelText(file + ' preview').textContent!
    click('Back to files')
  }
  click('Save ZIP')
  await tick()
  expect(extract()).toEqual(contents)
  const result = JSON.parse(contents['report.json']!)
  expect(result.notes).toBe('')
  expect(result.recording).toEqual({ capturedByApp: false, included: false })
  expect(result.finalContext.latest.events).toEqual(JSON.parse(contents['diagnostics.log']!))
  expect(result.finalContext.latest.events).toHaveLength(1)
  expect(preview.endsWith(contents['notes.txt']!)).toBe(true)
  for (const [name, value] of Object.entries(contents)) {
    if (name !== 'notes.txt') expect(value).not.toContain('The stream froze')
    for (const seed of [
      ...Object.values(local).flat(),
      'sensitive input text',
      'secret-input',
      'secret-mic',
      'Private microphone',
      'private-build-field',
      'Older session',
      'secret-token',
      'Qj5aBXoMRZ0rjx2-D4_Gww',
      'private.example',
    ]) {
      expect(value).not.toContain(seed)
      expect(preview).not.toContain(seed)
    }
  }
})

it('supports manual clipboard fallback, cancellation, retry and keyboard return to the opener', async () => {
  render(<DiagnosticsPanel />)
  await tick()
  click('Report a problem')
  await tick()
  fireEvent.change(description(), { target: { value: 'x'.repeat(4050) } })
  expect(description()).toHaveValue('x'.repeat(4000))
  click('Review report')
  writeText.mockRejectedValueOnce(new Error('sensitive clipboard error'))
  click('ZIP contents')
  click('Copy text')
  await tick()
  expect(screen.getByRole('alert')).toHaveTextContent('Clipboard blocked')
  expect(copyRegion()).toHaveFocus()
  fireEvent.keyDown(copyRegion(), { ctrlKey: true, key: 'a' })
  expect(window.getSelection()?.toString()).toBe(copyRegion().textContent)
  save.mockResolvedValueOnce(false).mockRejectedValueOnce(new Error('sensitive file path'))
  click('Save ZIP')
  await tick()
  expect(copyRegion()).toBeVisible()
  expect(screen.queryByText(/ZIP saved/)).toBeNull()
  click('Save ZIP')
  await tick()
  expect(screen.getByRole('alert')).toHaveTextContent('Couldn’t save')
  expect(screen.queryByText(/sensitive/)).toBeNull()
  click('Save ZIP')
  await tick()
  expect(screen.getByText(/ZIP saved/)).toBeVisible()
  expect(save.mock.calls[2]).toEqual(save.mock.calls[0])
  click('Done')
  await tick(20)
  expect(screen.getByRole('button', { name: 'Report a problem' })).toHaveFocus()
})

it('uses the first available sample when Help starts before build metadata arrives', async () => {
  let release!: () => void
  build = new Promise((resolve) => {
    release = () => resolve({ version: '0.1.3', commit: '3ecee3b' })
  })
  history.replaceState(null, '', '#diagnostics/report')
  render(<DiagnosticsPanel />)
  await tick(1)
  reading = { local: { ...local, sessionKey: 'later' }, snapshot: { ...fixture, connection: null } }
  await tick(1000)
  release()
  await tick()
  expect(screen.getByText(/includes one reading/)).toBeVisible()
  await tick(500)
  click('Review report')
  expect(copyRegion()).toHaveTextContent('24 ms')
  expect(copyRegion()).toHaveTextContent('3ecee3b')
})

describe('with the recorded history', () => {
  const hour = 60 * 60 * 1000
  const now = new Date(2026, 11, 23, 20, 14).getTime()
  const at = (hours: number, minutes: number) => new Date(2026, 11, 23, hours, minutes).getTime()
  const event = (atMs: number, message: string) => ({ atMs, atSeconds: 1, message })
  const reading = (atMs: number) => ({ atMs, connection: 'Connected', link: { rttMs: 24 } })
  const range = (name: string) => screen.getByRole('radio', { name })
  const log = () => {
    click('ZIP contents')
    click('View diagnostics.log')
    const text = screen.getByLabelText('diagnostics.log preview').textContent!
    click('Back to files')
    return text.split('\n').map((line) => JSON.parse(line) as { kind: string; atMs: number })
  }

  beforeEach(() => {
    vi.setSystemTime(now)
    useDisplay.setState({ clock: '24-hour' })
    recorded = {
      events: [
        event(at(8, 14), 'App started, version 0.1.4-alpha.8 (469fc4f6)'),
        event(at(11, 20), 'Connection interrupted'),
        event(at(11, 21), 'Connection restored'),
        event(at(19, 32), 'Audio output failed: device not available'),
        event(at(19, 33), 'Microphone open; audio output open'),
      ],
      notable: [false, true, true, true, true],
      readings: [reading(at(8, 15)), reading(at(19, 20)), reading(at(20, 13))],
    }
  })
  afterEach(() => useDisplay.setState(useDisplay.getInitialState(), true))

  it('starts on everything and trims the frozen history without losing the note', async () => {
    render(<DiagnosticsPanel />)
    await tick()
    click('Report a problem')
    await tick()
    expect(description()).toHaveFocus()
    expect(range('Everything')).toBeChecked()
    expect(screen.getByText('Your report covers 08:14 to 20:14.')).toBeVisible()
    click('Review report')
    expect(copyRegion().textContent).toContain(
      [
        'Covers 08:14 to 20:14. Latest problems:',
        '11:20   Connection interrupted',
        '11:21   Connection restored',
        '19:32   Audio output failed: device not available',
        '19:33   Microphone open; audio output open',
        'Now: round trip 24 ms. Voice encoder 32 kbps. Speaker buffer unavailable.',
      ].join('\n'),
    )
    expect(log().map((entry) => entry.kind)).toEqual([
      'event',
      'reading',
      'event',
      'event',
      'reading',
      'event',
      'event',
      'reading',
    ])
    click('Edit')
    fireEvent.change(description(), { target: { value: 'The sound was gone.' } })
    fireEvent.click(consent())
    // Later events belong to the next report.
    recorded!.events.push(event(now + 1000, 'Connection failed'))
    recorded!.notable.push(true)
    await tick(2000)
    fireEvent.click(range('1 hour'))
    expect(screen.getByText('Your report covers 19:14 to 20:14.')).toBeVisible()
    expect(description()).toHaveValue('The sound was gone.')
    expect(consent()).toBeChecked()
    click('Review report')
    expect(copyRegion()).not.toHaveTextContent('Connection')
    expect(copyRegion()).toHaveTextContent('19:32 Audio output failed')
    expect(log().map((entry) => entry.atMs)).toEqual([
      at(19, 20),
      at(19, 32),
      at(19, 33),
      at(20, 13),
    ])
    click('Edit')
    fireEvent.click(range('15 minutes'))
    click('Review report')
    expect(copyRegion()).toHaveTextContent('Covers 19:59 to 20:14. No problems recorded.')
    click('Save ZIP')
    await tick()
    expect(extract()['notes.txt']).toBe('The sound was gone.')
    expect(JSON.parse(extract()['report.json']!).finalContext.latest.transport.rttMs).toBe(24)
  })

  it('says when the history is shorter or began on an earlier day', async () => {
    vi.setSystemTime(now + 6 * hour)
    render(<DiagnosticsPanel />)
    await tick()
    click('Report a problem')
    await tick()
    expect(screen.getByText('Your report covers 23 Dec, 14:14 to 02:14.')).toBeVisible()
    fireEvent.click(range('6 hours'))
    expect(screen.getByText('Your report covers 23 Dec, 20:14 to 02:14.')).toBeVisible()
    click('Discard')
    recorded!.events = [event(now + 6 * hour - 40 * 60000, 'App started, version 1')]
    recorded!.notable = [false]
    recorded!.readings = []
    click('Report a problem')
    await tick()
    const short = 'Your report covers 01:34 to 02:14. There is no earlier history.'
    expect(screen.getByText(short)).toBeVisible()
    fireEvent.click(range('1 hour'))
    expect(screen.getByText(short)).toBeVisible()
    fireEvent.click(range('15 minutes'))
    expect(screen.getByText('Your report covers 01:59 to 02:14.')).toBeVisible()
    click('Review report')
    click('ZIP contents')
    expect(screen.getByText('Empty. No events available.')).toBeVisible()
  })

  it('covers the time before a lost connection and masks secrets in a changed file', async () => {
    const seed = 'https://private.example/join#Qj5aBXoMRZ0rjx2-D4_Gww'
    recorded!.events.push(event(at(20, 0), 'Connection failed ' + seed))
    recorded!.notable.push(true)
    recorded!.readings.push({ ...reading(at(20, 1)), connection: seed })
    history.replaceState(null, '', '#diagnostics/report')
    offline()
    render(<DiagnosticsPanel />)
    await tick()
    await tick()
    expect(screen.getByText('You’re offline. Your report covers 08:14 to 20:14.')).toBeVisible()
    click('Review report')
    expect(copyRegion()).toHaveTextContent('Now: offline.')
    expect(copyRegion()).toHaveTextContent('20:00 Connection failed [redacted URL]')
    expect(copyRegion()).not.toHaveTextContent('11:20')
    const text = JSON.stringify(log())
    expect(text).toContain('version 0.1.4-alpha.8 (469fc4f6)')
    expect(text).not.toContain('private.example')
  })
})
