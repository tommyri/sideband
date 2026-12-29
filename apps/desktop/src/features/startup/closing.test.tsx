import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { invokeBridge } from '../../lib/tauri'

vi.mock('../../lib/tauri', () => ({
  invokeBridge: vi.fn().mockResolvedValue(undefined),
  isTauri: () => true,
}))

beforeEach(() => {
  localStorage.clear()
  vi.mocked(invokeBridge).mockClear()
})
afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
  vi.resetModules()
})

/** Loads the saved choice again, as a launch does. */
async function launch() {
  vi.resetModules()
  const { applyClosing } = await import('./closing')
  const { ClosingSettings } = await import('./ClosingSettings')
  applyClosing()
  cleanup()
  render(<ClosingSettings />)
}
const keep = () => screen.getByRole('button', { name: /^Keep running in the tray/ })
const quit = () => screen.getByRole('button', { name: /^Quit Sideband/ })
const applied = (enabled: boolean) =>
  expect(invokeBridge).toHaveBeenLastCalledWith('set_close_to_tray', { enabled })

it('keeps running by default and remembers a change after a restart', async () => {
  await launch()
  expect(keep()).toHaveAttribute('aria-pressed', 'true')
  applied(true)

  fireEvent.click(quit())
  expect(quit()).toHaveAttribute('aria-pressed', 'true')
  expect(keep()).toHaveAttribute('aria-pressed', 'false')
  applied(false)

  vi.mocked(invokeBridge).mockClear()
  await launch()
  expect(quit()).toHaveAttribute('aria-pressed', 'true')
  applied(false)

  fireEvent.click(keep())
  applied(true)
  await launch()
  expect(keep()).toHaveAttribute('aria-pressed', 'true')
})

it('keeps the old choice when the new one can’t be saved', async () => {
  await launch()
  vi.mocked(invokeBridge).mockClear()
  vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
    throw new Error('full')
  })
  fireEvent.click(quit())
  expect(screen.getByRole('alert')).toHaveTextContent('Couldn’t save this choice on this device.')
  expect(keep()).toHaveAttribute('aria-pressed', 'true')
  expect(invokeBridge).not.toHaveBeenCalled()
})

it('says menu bar on a Mac', async () => {
  vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue('Mozilla/5.0 (Macintosh)')
  await launch()
  expect(screen.getByRole('button', { name: /^Keep running in the menu bar/ })).toHaveTextContent(
    'Quit from the menu bar icon.',
  )
})
