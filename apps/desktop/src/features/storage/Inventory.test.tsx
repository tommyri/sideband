import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { Inventory } from './Inventory'
import {
  applyUploads,
  reviewUploads,
  uploadBreakdown,
  uploadFiles,
  type Overview,
  type StorageProps,
  type UploadFile,
} from './api'

vi.mock('./api', async (original) => ({
  ...(await original<typeof import('./api')>()),
  uploadBreakdown: vi.fn(),
  uploadFiles: vi.fn(),
  reviewUploads: vi.fn(),
  applyUploads: vi.fn(),
}))

const MiB = 1024 ** 2
const general = { id: 'general', name: 'general', files: 2, bytes: 44 * MiB }
const green = { id: 'green', name: 'Green Room', files: 1, bytes: MiB }
const mina = { id: 'mina', name: 'Mina', files: 3, bytes: 45 * MiB }
const usage = {
  files: 5,
  bytes: 55 * MiB,
  storedBytes: 33 * MiB,
  reclaimableBytes: 33 * MiB,
  privateFiles: 2,
  privateBytes: 10 * MiB,
}
const overview: Overview = {
  policy: { revision: 'revision', period: null, needsChoice: false },
  usage,
  change: null,
}
const upload: UploadFile = {
  id: 'live',
  filename: 'Live set.mp4',
  channelId: general.id,
  channelName: general.name,
  memberId: mina.id,
  memberName: mina.name,
  size: 22 * MiB,
  createdAtMs: Date.UTC(2026, 11, 12),
}
const review = {
  token: 'preview',
  usage: {
    files: 1,
    bytes: upload.size,
    storedBytes: upload.size,
    reclaimableBytes: 0,
    privateFiles: 0,
    privateBytes: 0,
  },
}
beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(uploadFiles).mockResolvedValue([upload])
  vi.mocked(uploadBreakdown).mockImplementation(async (_, group) =>
    group === 'channel' ? [general, green] : [mina],
  )
  vi.mocked(reviewUploads).mockResolvedValue(review)
  vi.mocked(applyUploads).mockResolvedValue(review)
})
afterEach(cleanup)

const button = (name: string) => screen.getByRole('button', { name })
const click = (name: string) => fireEvent.click(button(name))
const scope = () => screen.getByRole('checkbox', { name: /Include private uploads/ })
const remove = () => click('Review removal')
function mount(tab: 'files' | 'overview' = 'files', initial = overview) {
  const props = {
    serverId: 'server',
    overview: initial,
    channelKinds: new Map([
      ['general', 2],
      ['green', 3],
    ]),
    connected: true,
    waiting: false,
    recheck: vi.fn(),
    selectTab: vi.fn(),
    close: vi.fn(),
    refresh: vi.fn<StorageProps['refresh']>().mockResolvedValue(initial),
    confirmReview: vi.fn<StorageProps['confirmReview']>().mockResolvedValue(false),
    setNotice: vi.fn(),
  }
  const { unmount, rerender } = render(<Inventory {...props} tab={tab} />)
  return { ...props, unmount, openFiles: () => rerender(<Inventory {...props} tab="files" />) }
}

it('distinguishes disk space from upload sizes and groups private uploads together', async () => {
  const { selectTab } = mount('overview')
  expect(screen.getByText('33 MiB on disk')).toBeVisible()
  expect(screen.getByText('5 uploads · 55 MiB')).toBeVisible()
  expect(screen.getByText('10 MiB')).toBeVisible()
  expect(await screen.findByText('#general')).toBeVisible()
  expect(screen.getByText('Green Room')).toBeVisible()
  click('Members')
  expect(await screen.findByText('Mina')).toBeVisible()
  expect(screen.queryByText('#general')).toBeNull()
  expect(screen.getByText('Private uploads')).toBeVisible()
  click('View files')
  expect(selectTab).toHaveBeenCalledWith('files')
})

it('disables cleanup on an empty server', () => {
  mount('overview', {
    ...overview,
    usage: { ...usage, files: 0, bytes: 0, storedBytes: 0, privateFiles: 0, privateBytes: 0 },
  })
  expect(screen.getByText('No uploads yet')).toBeVisible()
  expect(button('View files')).toBeDisabled()
  expect(button('Clean up by rule')).toBeDisabled()
  expect(uploadBreakdown).not.toHaveBeenCalled()
})

it('allows only an explicit size or date opt-in when every upload is private', async () => {
  vi.mocked(uploadBreakdown).mockResolvedValue([])
  vi.mocked(uploadFiles).mockResolvedValue([])
  const allPrivate = {
    ...overview,
    usage: { ...usage, privateFiles: usage.files, privateBytes: usage.bytes },
  }
  const { openFiles, selectTab } = mount('overview', allPrivate)
  expect(button('View files')).toBeDisabled()
  click('Clean up by rule')
  expect(selectTab).toHaveBeenCalledWith('files')
  openFiles()
  expect(scope()).not.toBeChecked()
  expect(button('Channel')).toBeDisabled()
  expect(button('Member')).toBeDisabled()
  click('Older than')
  fireEvent.change(screen.getByLabelText('Older than'), { target: { value: '2026-01-01' } })
  fireEvent.click(scope())
  remove()
  await waitFor(() => expect(button('Review removal')).toBeEnabled())
  expect(reviewUploads).toHaveBeenCalledWith('server', {
    kind: 'cleanup',
    rule: { kind: 'olderThan', beforeMs: Date.UTC(2026, 0, 1), serverWide: true },
  })
  expect(uploadFiles).not.toHaveBeenCalled()
})

it('ignores a late response from a previous sort', async () => {
  let finish!: (rows: UploadFile[]) => void
  vi.mocked(uploadFiles).mockReturnValueOnce(
    new Promise((resolve) => {
      finish = resolve
    }),
  )
  mount()
  click('Oldest')
  expect(await screen.findByText(upload.filename)).toBeVisible()
  await act(async () => finish([{ ...upload, id: 'late', filename: 'Late response.txt' }]))
  expect(screen.queryByText('Late response.txt')).toBeNull()
})

it('counts complete compact rows before the resize observer fires', async () => {
  const height = vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(172)
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
    },
  )
  try {
    vi.mocked(uploadFiles).mockResolvedValue(
      Array.from({ length: 8 }, (_, i) => ({ ...upload, id: String(i) })),
    )
    mount('files', { ...overview, usage: { ...usage, files: 10 } })
    expect(await screen.findByText('1–3 of 8 files')).toBeVisible()
    fireEvent.scroll(screen.getByRole('group', { name: 'Uploads' }), { target: { scrollTop: 59 } })
    expect(screen.getByText('2–4 of 8 files')).toBeVisible()
  } finally {
    vi.unstubAllGlobals()
    height.mockRestore()
  }
})

it('keeps selections through page loads and sorting, and never applies a cancelled review', async () => {
  const page = Array.from({ length: 100 }, (_, index) => ({
    ...upload,
    id: String(index),
    filename: `File ${index}`,
  }))
  vi.mocked(uploadFiles).mockResolvedValueOnce(page).mockResolvedValueOnce([page[99]!, upload])
  mount('files', { ...overview, usage: { ...usage, files: 103 } })
  expect(button('Review removal')).toBeDisabled()
  fireEvent.click(await screen.findByText('File 0'))
  fireEvent.scroll(screen.getByRole('group', { name: 'Uploads' }))
  fireEvent.click(await screen.findByText(upload.filename))
  expect(uploadFiles).toHaveBeenCalledWith('server', 'largest', 100, 100)
  expect(screen.getAllByText('File 99')).toHaveLength(1)
  click('Oldest')
  expect(await screen.findByRole('checkbox')).toBeChecked()
  expect(screen.getByText('2 selected')).toBeVisible()
  remove()
  await waitFor(() => expect(button('Review removal')).toBeEnabled())
  expect(reviewUploads).toHaveBeenCalledWith('server', {
    kind: 'cleanup',
    rule: { kind: 'selection', ids: ['0', 'live'] },
  })
  expect(screen.getByRole('checkbox')).toBeChecked()
  expect(button('Review removal')).toHaveFocus()
  expect(applyUploads).not.toHaveBeenCalled()
})

it('uses the reviewed token and reports reclaimable bytes for one selected file', async () => {
  const { confirmReview, refresh, selectTab, setNotice } = mount()
  confirmReview.mockResolvedValue(true)
  fireEvent.click(await screen.findByText(upload.filename))
  remove()
  await waitFor(() => expect(refresh).toHaveBeenCalled())
  expect(confirmReview).toHaveBeenCalledWith({
    title: 'Remove 1 file?',
    description: 'Live set.mp4  ·  #general',
    usage: review.usage,
  })
  expect(applyUploads).toHaveBeenCalledWith(
    'server',
    { kind: 'cleanup', rule: { kind: 'selection', ids: ['live'] } },
    'preview',
  )
  expect(selectTab).toHaveBeenCalledWith('overview')
  expect(setNotice).toHaveBeenCalledWith('1 file removed. Estimated space freed · 0 MiB')
})

it('resets explicit private scope on threshold and rule changes and reviews dates in UTC', async () => {
  const { confirmReview } = mount()
  click('Clean up by rule')
  expect(scope()).not.toBeChecked()
  fireEvent.click(scope())
  fireEvent.change(screen.getByRole('spinbutton'), { target: { value: '19' } })
  expect(scope()).not.toBeChecked()
  fireEvent.click(scope())
  remove()
  await waitFor(() => expect(button('Review removal')).toBeEnabled())
  expect(reviewUploads).toHaveBeenCalledWith('server', {
    kind: 'cleanup',
    rule: { kind: 'largerThan', bytes: 19 * MiB, serverWide: true },
  })
  click('Older than')
  expect(scope()).not.toBeChecked()
  fireEvent.change(screen.getByLabelText('Older than'), { target: { value: '2026-12-01' } })
  remove()
  await waitFor(() => expect(button('Review removal')).toBeEnabled())
  expect(reviewUploads).toHaveBeenLastCalledWith('server', {
    kind: 'cleanup',
    rule: { kind: 'olderThan', beforeMs: Date.UTC(2026, 11, 1), serverWide: false },
  })
  expect(confirmReview).toHaveBeenLastCalledWith(
    expect.objectContaining({ description: 'Files uploaded before 1 December 2026' }),
  )
})

it('offers only visible groups and never carries private scope into a channel or member rule', async () => {
  mount()
  click('Clean up by rule')
  fireEvent.click(scope())
  click('Channel')
  await screen.findByRole('option', { name: 'Green Room' })
  expect(screen.queryByRole('checkbox')).toBeNull()
  fireEvent.change(screen.getByRole('combobox'), { target: { value: green.id } })
  remove()
  await waitFor(() => expect(button('Review removal')).toBeEnabled())
  expect(reviewUploads).toHaveBeenCalledWith('server', {
    kind: 'cleanup',
    rule: { kind: 'channel', channelId: green.id },
  })
  click('Member')
  await screen.findByRole('option', { name: mina.name })
  remove()
  await waitFor(() => expect(button('Review removal')).toBeEnabled())
  expect(reviewUploads).toHaveBeenLastCalledWith('server', {
    kind: 'cleanup',
    rule: { kind: 'member', memberId: mina.id },
  })
  click('Larger than')
  expect(scope()).not.toBeChecked()
})

it('preserves a rule with no matches and requests a new confirmation after a conflict', async () => {
  const { confirmReview, close } = mount()
  confirmReview.mockResolvedValue(true)
  vi.mocked(reviewUploads)
    .mockResolvedValueOnce({ ...review, usage: { ...review.usage, files: 0 } })
    .mockResolvedValueOnce(review)
    .mockResolvedValueOnce({ token: 'new', usage })
  vi.mocked(applyUploads)
    .mockRejectedValueOnce({ code: 'conflict' })
    .mockResolvedValueOnce({ token: 'new', usage })
  click('Clean up by rule')
  fireEvent.change(screen.getByRole('spinbutton'), { target: { value: '23' } })
  fireEvent.click(scope())
  remove()
  fireEvent.click(await screen.findByRole('button', { name: 'Edit rule' }))
  expect(button('Larger than')).toHaveFocus()
  expect(screen.getByRole('spinbutton')).toHaveValue(23)
  expect(scope()).toBeChecked()
  expect(confirmReview).not.toHaveBeenCalled()
  remove()
  fireEvent.click(await screen.findByRole('button', { name: 'Review again' }))
  expect(await screen.findByText('5 files removed')).toBeVisible()
  expect(button('Done')).toHaveFocus()
  expect(confirmReview).toHaveBeenCalledTimes(2)
  expect(confirmReview).toHaveBeenLastCalledWith({
    title: 'Remove 5 files?',
    description: 'Files larger than 23 MiB across the server',
    usage,
  })
  expect(applyUploads).toHaveBeenLastCalledWith(
    'server',
    { kind: 'cleanup', rule: { kind: 'largerThan', bytes: 23 * MiB, serverWide: true } },
    'new',
  )
  click('Done')
  expect(close).toHaveBeenCalled()
})

it('clears invalid selections and suppresses late previews after closing', async () => {
  const { confirmReview, unmount, refresh } = mount()
  vi.mocked(reviewUploads).mockRejectedValueOnce({ code: 'conflict' })
  fireEvent.click(await screen.findByText(upload.filename))
  remove()
  await waitFor(() => expect(refresh).toHaveBeenCalled())
  expect(await screen.findByRole('checkbox')).not.toBeChecked()
  fireEvent.click(screen.getByRole('checkbox'))
  remove()
  unmount()
  await act(async () => {})
  expect(confirmReview).not.toHaveBeenCalled()
  expect(applyUploads).not.toHaveBeenCalled()
})

it.each([
  ['the files are gone', { ...review, token: 'none', usage: { ...review.usage, files: 0 } }],
  ['nothing was removed', review],
  ['other files match', { ...review, token: 'other' }],
])('checks an interrupted removal without repeating it: %s', async (outcome, next) => {
  const props = {
    serverId: 'server',
    overview,
    channelKinds: new Map([['general', 2]]),
    recheck: vi.fn(),
    selectTab: vi.fn(),
    close: vi.fn(),
    refresh: vi.fn<StorageProps['refresh']>().mockResolvedValue(overview),
    confirmReview: vi.fn<StorageProps['confirmReview']>().mockResolvedValue(true),
    setNotice: vi.fn(),
  }
  vi.mocked(applyUploads).mockReturnValue(new Promise(() => {}))
  const show = (connected: boolean) => (
    <Inventory {...props} tab="files" connected={connected} waiting={!connected} />
  )
  const ui = render(show(true))
  fireEvent.click(await screen.findByRole('checkbox', { name: /Live set/ }))
  remove()
  await waitFor(() => expect(applyUploads).toHaveBeenCalled())
  ui.rerender(show(false))
  expect(screen.getByRole('alert')).toHaveTextContent('Your changes may have been saved.')
  expect(screen.getByRole('checkbox', { name: /Live set/ })).toBeDisabled()
  expect(button('Review removal')).toBeDisabled()
  vi.mocked(reviewUploads).mockResolvedValue(next)
  ui.rerender(show(true))
  if (outcome === 'the files are gone') await screen.findByText('1 file removed')
  else
    await waitFor(() =>
      expect(props.setNotice).toHaveBeenLastCalledWith(
        outcome === 'nothing was removed' ? 'Couldn’t save.' : 'The matching files have changed.',
      ),
    )
  expect(applyUploads).toHaveBeenCalledTimes(1)
})

function reconnecting() {
  const props = {
    serverId: 'server',
    overview,
    channelKinds: new Map([['general', 2]]),
    recheck: vi.fn(),
    selectTab: vi.fn(),
    close: vi.fn(),
    refresh: vi.fn<StorageProps['refresh']>().mockResolvedValue(overview),
    confirmReview: vi.fn<StorageProps['confirmReview']>().mockResolvedValue(true),
    setNotice: vi.fn(),
  }
  const show = (connected: boolean) => (
    <Inventory {...props} tab="files" connected={connected} waiting={!connected} />
  )
  const ui = render(show(true))
  return { ...props, online: (connected: boolean) => ui.rerender(show(connected)) }
}

it('stops a review when the connection drops', async () => {
  let answer!: (value: typeof review) => void
  vi.mocked(reviewUploads).mockReturnValueOnce(new Promise((resolve) => (answer = resolve)))
  const { online, confirmReview } = reconnecting()
  fireEvent.click(await screen.findByRole('checkbox', { name: /Live set/ }))
  remove()
  online(false)
  online(true)
  expect(button('Review removal')).toBeEnabled()
  await act(async () => answer(review))
  expect(confirmReview).not.toHaveBeenCalled()
  expect(applyUploads).not.toHaveBeenCalled()
})

it('does not say that nothing was removed after an interrupted second review', async () => {
  const { online, setNotice } = reconnecting()
  vi.mocked(applyUploads)
    .mockRejectedValueOnce({ code: 'conflict' })
    .mockReturnValueOnce(new Promise(() => {}))
  fireEvent.click(await screen.findByRole('checkbox', { name: /Live set/ }))
  remove()
  fireEvent.click(await screen.findByRole('button', { name: 'Review again' }))
  await waitFor(() => expect(applyUploads).toHaveBeenCalledTimes(2))
  online(false)
  await waitFor(() => expect(screen.queryByText(/No files were removed/)).toBeNull())
  expect(screen.getByRole('alert')).toHaveTextContent('Your changes may have been saved.')
  vi.mocked(reviewUploads).mockRejectedValue({ code: 'conflict' })
  online(true)
  await waitFor(() =>
    expect(setNotice).toHaveBeenLastCalledWith('The matching files have changed.'),
  )
  expect(screen.queryByText(/No files were removed/)).toBeNull()
  expect(applyUploads).toHaveBeenCalledTimes(2)
})
