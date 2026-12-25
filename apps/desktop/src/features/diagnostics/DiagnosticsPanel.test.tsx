import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { DiagnosticsPanel } from './DiagnosticsPanel'
import { DiagnosticsLauncher } from './DiagnosticsLauncher'
import { invokeBridge } from '../../lib/tauri'
import { useAppStore } from '../../store/app-store'
import { fixture, local } from './fixture'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
let reading = { snapshot: fixture, local }
const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
beforeEach(() => {
  reading = { snapshot: fixture, local }
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'diagnostics_snapshot') return reading
    if (command === 'test_build_identity') return { commit: 'test' }
    if (command === 'export_test_report') return '/Downloads/report.zip'
    if (command === 'diagnostics_selection' || command === 'open_diagnostics') return
    if (command === 'audio_environment')
      return {
        preferences: { input: 'secret-input', binding: 'secret-key' },
        devices: [{ id: 'secret-input', name: 'private microphone' }],
      }
    throw new Error('No environment')
  })
})
afterEach(() => {
  cleanup()
  vi.useRealTimers()
  vi.clearAllMocks()
})
it('routes the exact shortcut to the native window, forwards selection and never polls in main', async () => {
  render(<DiagnosticsLauncher />)
  act(() => useAppStore.getState().selectServer('second'))
  expect(invokeBridge).toHaveBeenCalledWith('diagnostics_selection', { serverId: 'second' })
  const key = { code: 'KeyD', ctrlKey: true, shiftKey: true }
  for (const other of [{ repeat: true }, { altKey: true }, { metaKey: true }, { shiftKey: false }])
    fireEvent.keyDown(window, { ...key, ...other })
  expect(invokeBridge).not.toHaveBeenCalledWith('open_diagnostics')
  fireEvent.keyDown(window, key)
  expect(invokeBridge).toHaveBeenCalledWith('open_diagnostics')
  expect(invokeBridge).not.toHaveBeenCalledWith('diagnostics_snapshot')
})
it('isolates local values and exports the same frozen report that was previewed', async () => {
  // A future event may contain a URL. The separate log in the ZIP must
  // never bypass the redaction applied to the preview.
  const invitation = 'https://private.example/join#Qj5aBXoMRZ0rjx2-D4_Gww'
  reading = {
    local,
    snapshot: {
      ...fixture,
      events: [...fixture.events, { atMs: 1000, atSeconds: 1, message: invitation }],
    },
  }
  render(<DiagnosticsPanel />)
  await screen.findByText('24 ms')
  click('Connection')
  expect(screen.getByText(local.host)).toBeVisible()
  expect(screen.getByText(/2 of 100 outbound · 1 of 208 inbound/)).toBeVisible()
  click('Voice')
  expect(screen.getByText('private microphone')).toBeVisible()
  click('Preview report')
  const preview = screen.getByLabelText('Diagnostics export preview').textContent!
  const latest = JSON.parse(preview).finalContext.latest
  for (const key of [
    'app',
    'connection',
    'transport',
    'voice',
    'details',
    'sending',
    'watching',
    'storage',
    'events',
  ])
    expect(latest).toHaveProperty(key)
  click('Save log bundle')
  await screen.findByText('Saved to Downloads.')
  const call = vi.mocked(invokeBridge).mock.calls.find(([c]) => c === 'export_test_report')
  const files = call?.[1]?.files as { name: string; bytes: number[] }[]
  expect(files.map((f) => f.name)).toEqual([
    'report.json',
    'schema.json',
    'diagnostics.log',
    'notes.txt',
  ])
  const contents = files.map((file) => new TextDecoder().decode(new Uint8Array(file.bytes)))
  expect(contents[0]).toBe(preview)
  expect(latest.events).toEqual([
    ...fixture.events,
    { atMs: 1000, atSeconds: 1, message: '[redacted URL]' },
  ])
  expect(JSON.parse(contents[2]!)).toEqual(latest.events)
  expect(contents[3]).toBe('')
  for (const text of contents)
    for (const secret of [
      'secret-input',
      'secret-key',
      'private microphone',
      'private.example',
      'Qj5aBXoMRZ0rjx2-D4_Gww',
      ...Object.values(local).flat(),
    ])
      expect(text).not.toContain(secret)
})
it('keeps sampling behind the preview, resets on reconnect and stops on unmount', async () => {
  vi.useFakeTimers()
  const view = render(<DiagnosticsPanel />)
  await act(() => vi.advanceTimersByTimeAsync(0))
  click('Preview report')
  const initial = screen.getByLabelText('Diagnostics export preview').textContent
  reading = { local, snapshot: { ...fixture, transport: { ...fixture.transport!, rttMs: 91 } } }
  await act(() => vi.advanceTimersByTimeAsync(500))
  expect(screen.getByLabelText('Diagnostics export preview').textContent).toEqual(initial)
  reading = { ...reading, local: { ...local, sessionKey: 'new connection' } }
  await act(() => vi.advanceTimersByTimeAsync(500))
  expect(screen.queryByLabelText('Diagnostics export preview')).toBeNull()
  expect(screen.getByText('91 ms')).toBeVisible()
  click('Preview report')
  expect(
    JSON.parse(screen.getByLabelText('Diagnostics export preview').textContent!).events,
  ).toHaveLength(1)
  view.unmount()
  vi.clearAllMocks()
  await act(() => vi.advanceTimersByTimeAsync(12000))
  expect(invokeBridge).not.toHaveBeenCalled()
})
it('keeps the preview available after a save failure', async () => {
  render(<DiagnosticsPanel />)
  await screen.findByText('24 ms')
  click('Preview report')
  vi.mocked(invokeBridge).mockRejectedValueOnce({
    code: 'io',
    message: 'Could not create the reports folder.',
  })
  click('Save log bundle')
  await screen.findByText(/Could not create the reports folder/)
  expect(screen.getByLabelText('Diagnostics export preview')).toBeVisible()
})

it('follows a pause of the global shortcuts and never calls it listening', async () => {
  vi.useFakeTimers()
  const answer = vi.mocked(invokeBridge).getMockImplementation()!
  let suspended = false
  vi.mocked(invokeBridge).mockImplementation(async (command, args) =>
    command === 'input_snapshot'
      ? { running: true, suspended, backend: 'macOS CGEventTap' }
      : answer(command, args),
  )
  render(<DiagnosticsPanel />)
  const tick = () => act(() => vi.advanceTimersByTimeAsync(1000))
  await tick()
  click('Voice')
  for (suspended of [false, true, false]) {
    await tick()
    const status = suspended ? 'Suspended' : 'Listening'
    expect(screen.getByText(status + ' · macOS CGEventTap')).toBeVisible()
    expect(screen.queryAllByText(/Global input listening/)).toHaveLength(suspended ? 0 : 1)
  }
})
