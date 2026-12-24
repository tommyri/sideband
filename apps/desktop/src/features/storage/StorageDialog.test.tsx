import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import type { ServerView } from '../../lib/generated/ServerView'
import { AdminSection } from '../settings/adminSection'
import { getUploadStorage, type Overview } from './api'
import { StorageDialog } from './StorageDialog'

vi.mock('./api', async (original) => ({
  ...(await original<typeof import('./api')>()),
  getUploadStorage: vi.fn(),
  uploadBreakdown: vi.fn(async () => []),
}))
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(async () => []) }))

const overview: Overview = {
  policy: { period: { value: 7, unit: 'days' }, revision: '1', needsChoice: false },
  usage: {
    files: 0,
    bytes: 0,
    storedBytes: 0,
    reclaimableBytes: 0,
    privateFiles: 0,
    privateBytes: 0,
  },
  change: null,
}
const server = { id: 'server', label: 'Night Shift', status: { kind: 'connected' } }

afterEach(() => {
  cleanup()
  vi.useRealTimers()
})

it('reads again by itself when the first read after reconnecting fails', async () => {
  vi.mocked(getUploadStorage).mockResolvedValue(overview)
  const section = () => {}
  const show = (connected: boolean) => (
    <AdminSection value={section}>
      <StorageDialog
        server={server as ServerSummary}
        view={{ channels: [] } as unknown as ServerView}
        connected={connected}
        close={() => {}}
      />
    </AdminSection>
  )
  const ui = render(show(true))
  await screen.findByText('No files to clean up')
  fireEvent.click(screen.getByRole('tab', { name: 'Retention' }))
  fireEvent.click(screen.getByRole('button', { name: 'Forever' }))
  ui.rerender(show(false))
  vi.useFakeTimers()
  vi.mocked(getUploadStorage).mockRejectedValueOnce({ code: 'client', message: 'Unreachable' })
  ui.rerender(show(true))
  await act(async () => {})
  expect(screen.getByRole('alert')).toHaveTextContent('Unreachable')
  expect(screen.getByRole('button', { name: 'Save retention' })).toBeDisabled()
  await act(async () => vi.advanceTimersByTime(5000))
  expect(screen.queryByRole('alert')).toBeNull()
  expect(screen.getByRole('button', { name: 'Save retention' })).toBeEnabled()
})
