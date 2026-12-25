import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { invokeBridge } from '../../lib/tauri'
import { defaults, save } from './audio/store'
import { closeSettings, openSettings, useSettings } from './navigation'
import { ResetBar, ResetNotice } from './ResetNotice'
import { useSettingsReset } from './settingsReset'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => true }))
afterEach(() => {
  cleanup()
  closeSettings()
  useSettingsReset.setState({ audio: false, shortcuts: false, bar: false })
})

async function start(audio: boolean, shortcuts: boolean) {
  vi.mocked(invokeBridge).mockResolvedValue({ audio, shortcuts })
  render(
    <>
      <ResetBar />
      <ResetNotice page="audio" />
      <ResetNotice page="shortcuts" />
    </>,
  )
  await act(async () => {})
}
const bar = () => screen.queryByRole('region', { name: 'Settings were reset' })

it.each([
  [true, true, 'Audio settings and shortcuts were reset.', 'Open Audio', 'audio'],
  [true, false, 'Audio settings were reset.', 'Open Audio', 'audio'],
  [false, true, 'Shortcuts were reset.', 'Set shortcuts', 'shortcuts'],
])(
  'says what was reset (%s, %s) and opens its page',
  async (audio, shortcuts, text, open, page) => {
    await start(audio, shortcuts)
    expect(bar()).toHaveTextContent(
      text + 'The file was damaged. Sideband is using the defaults.' + open,
    )
    expect(screen.getAllByRole('button', { name: 'Got it' })).toHaveLength(+audio + +shortcuts)
    fireEvent.click(screen.getByRole('button', { name: open }))
    expect(useSettings.getState().route?.section).toBe(page)
    expect(bar()).toBeNull()
    act(() => closeSettings())
    expect(bar()).toBeNull()
  },
)

it('says nothing when no settings were reset', async () => {
  await start(false, false)
  expect(bar()).toBeNull()
  expect(screen.queryByRole('button')).toBeNull()
})

it('stays while other pages are open, until Dismiss', async () => {
  await start(true, true)
  act(() => openSettings('help'))
  expect(bar()).not.toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Dismiss' }))
  expect(bar()).toBeNull()
  expect(screen.getAllByRole('button', { name: 'Got it' })).toHaveLength(2)
})

it('ends on each page separately, with Got it or a save', async () => {
  await start(true, true)
  await act(() => save(defaults))
  expect(screen.queryByText('These are the defaults.', { exact: false })).toBeInTheDocument()
  expect(screen.getAllByRole('button', { name: 'Got it' })).toHaveLength(1)
  fireEvent.click(screen.getByRole('button', { name: 'Got it' }))
  expect(screen.queryByRole('button', { name: 'Got it' })).toBeNull()
})
