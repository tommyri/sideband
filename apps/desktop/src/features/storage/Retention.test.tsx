import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { Retention } from './Retention'
import { applyUploads, reviewUploads, type Overview, type StorageProps } from './api'

vi.mock('./api', async (original) => ({
  ...(await original<typeof import('./api')>()),
  reviewUploads: vi.fn(),
  applyUploads: vi.fn(),
}))

const usage = {
  files: 34,
  bytes: 226,
  storedBytes: 214,
  reclaimableBytes: 208,
  privateFiles: 6,
  privateBytes: 32,
}
const review = { usage, token: 'reviewed' }
const fresh: Overview = {
  policy: { period: { value: 7, unit: 'days' }, revision: '1', needsChoice: false },
  usage,
  change: null,
}
const forever: Overview = {
  ...fresh,
  policy: { period: null, revision: '2', needsChoice: false },
  change: { actorName: 'Mina', changedAtMs: 10 },
}
const upgrade: Overview = {
  ...fresh,
  policy: { period: null, revision: '0', needsChoice: true },
}

beforeEach(() => {
  vi.mocked(reviewUploads).mockReset().mockResolvedValue(review)
  vi.mocked(applyUploads).mockReset().mockResolvedValue(review)
})
afterEach(cleanup)

function mount(overview = fresh) {
  const props = {
    serverId: 'server',
    overview,
    channelKinds: new Map(),
    connected: true,
    waiting: false,
    recheck: vi.fn(),
    selectTab: vi.fn(),
    close: vi.fn(),
    refresh: vi.fn<StorageProps['refresh']>().mockResolvedValue(overview),
    confirmReview: vi.fn<StorageProps['confirmReview']>().mockResolvedValue(true),
    setNotice: vi.fn(),
  }
  const { rerender, unmount } = render(<Retention {...props} />)
  const update = (next: Overview) => rerender(<Retention {...props} overview={next} />)
  return { ...props, update, unmount }
}

const button = (name: string) => screen.getByRole('button', { name })
const amount = () => screen.getByLabelText('Retention amount')
const unit = () => screen.getByLabelText('Time unit')
const changeAmount = (value: string) => fireEvent.change(amount(), { target: { value } })

it('keeps upgraded servers on Forever until explicitly confirmed', async () => {
  const { confirmReview, refresh, update, setNotice } = mount(upgrade)
  expect(screen.getByRole('status')).toHaveTextContent('This server was upgraded')
  expect(button('Forever')).toHaveAttribute('aria-pressed', 'true')
  fireEvent.click(button('Set a period'))
  expect(amount()).toHaveValue('7')
  fireEvent.click(button('Cancel'))
  expect(reviewUploads).not.toHaveBeenCalled()
  refresh.mockImplementationOnce(async () => {
    update(forever)
    return forever
  })
  fireEvent.click(button('Keep forever'))
  await waitFor(() => expect(setNotice).toHaveBeenCalledWith('Changes saved'))
  const change = { kind: 'retention', period: null, revision: '0' }
  expect(reviewUploads).toHaveBeenCalledWith('server', change)
  expect(confirmReview).not.toHaveBeenCalled()
  expect(applyUploads).toHaveBeenCalledWith('server', change, 'reviewed')
  expect(screen.queryByText('Choose a period for this server')).toBeNull()
  expect(button('Save retention')).toBeDisabled()
})

it('shows private totals in the review, preserves a cancelled draft and saves only a new review', async () => {
  const { confirmReview, refresh, update, setNotice } = mount(forever)
  confirmReview.mockResolvedValueOnce(false)
  fireEvent.click(button('Set a period'))
  fireEvent.click(button('Review changes'))
  await waitFor(() => expect(button('Review changes')).toBeEnabled())
  expect(confirmReview).toHaveBeenCalledWith({
    title: 'Keep files for 7 days?',
    description: 'Forever → 7 days · All conversations',
    usage,
    retention: true,
  })
  expect(applyUploads).not.toHaveBeenCalled()
  expect(amount()).toHaveValue('7')
  changeAmount('1')
  fireEvent.change(unit(), { target: { value: 'months' } })
  const period = { value: 1, unit: 'months' } as const
  const saved = { ...fresh, policy: { ...fresh.policy, period, revision: '3' } }
  vi.mocked(reviewUploads).mockResolvedValueOnce({ ...review, token: 'latest' })
  refresh.mockImplementationOnce(async () => {
    update(saved)
    return saved
  })
  fireEvent.click(button('Review changes'))
  await waitFor(() => expect(setNotice).toHaveBeenCalledWith('Changes saved'))
  expect(confirmReview).toHaveBeenLastCalledWith(
    expect.objectContaining({ title: 'Keep files for 1 month?' }),
  )
  expect(applyUploads).toHaveBeenCalledWith(
    'server',
    { kind: 'retention', period, revision: '2' },
    'latest',
  )
  expect(unit()).toHaveValue('months')
  expect(button('Save retention')).toBeDisabled()
  expect(screen.queryByRole('alert')).toBeNull()
})

it('rejects invalid amounts before review and recognizes a return to the original period', () => {
  mount()
  expect(button('Save retention')).toBeDisabled()
  expect(screen.getAllByRole('option').map((option) => option.textContent)).toEqual([
    'Days',
    'Weeks',
    'Months',
    'Years',
  ])
  for (const value of ['', '0', '-2', '1.5', '1e2', '4294967296']) {
    changeAmount(value)
    expect(amount()).toHaveAttribute('aria-invalid', 'true')
    expect(screen.getByRole('alert')).toHaveTextContent('Enter a positive number')
    expect(button('Review changes')).toBeDisabled()
  }
  changeAmount('7')
  expect(button('Save retention')).toBeDisabled()
  fireEvent.click(button('Forever'))
  expect(button('Save retention')).toBeEnabled()
  expect(screen.queryByRole('alert')).toBeNull()
  expect(reviewUploads).not.toHaveBeenCalled()
})

it('updates a clean tab live, but requires a deliberate reload to replace edits', () => {
  const { update } = mount(forever)
  update(fresh)
  expect(amount()).toHaveValue('7')
  changeAmount('12')
  update(forever)
  expect(screen.getByRole('alert')).toHaveTextContent('Mina changed retention to Forever')
  expect(amount()).toHaveValue('12')
  fireEvent.click(button('Load changes'))
  expect(button('Forever')).toHaveAttribute('aria-pressed', 'true')
  expect(button('Save retention')).toBeDisabled()
  expect(applyUploads).not.toHaveBeenCalled()
})

it('does not submit twice or report a conflict when our event arrives before the reply', async () => {
  const { update, refresh } = mount()
  let finish!: () => void
  const pending = new Promise<typeof review>((resolve) => {
    finish = () => resolve(review)
  })
  vi.mocked(applyUploads).mockReturnValueOnce(pending)
  refresh.mockResolvedValueOnce(forever)
  fireEvent.click(button('Forever'))
  fireEvent.click(button('Save retention'))
  await waitFor(() => expect(applyUploads).toHaveBeenCalledTimes(1))
  update(forever)
  expect(screen.queryByRole('alert')).toBeNull()
  expect(button('Save retention')).toHaveAttribute('aria-disabled', 'true')
  fireEvent.click(button('Save retention'))
  await act(async () => finish())
  expect(reviewUploads).toHaveBeenCalledTimes(1)
  expect(button('Save retention')).toBeDisabled()
  expect(screen.queryByRole('alert')).toBeNull()
})

it('refreshes after a conflict and keeps the draft even without editor attribution', async () => {
  const { update, refresh } = mount()
  const latest = { ...forever, change: null }
  refresh.mockImplementationOnce(async () => {
    update(latest)
    return latest
  })
  vi.mocked(applyUploads).mockRejectedValueOnce({ code: 'conflict' })
  changeAmount('3')
  fireEvent.click(button('Review changes'))
  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Another administrator changed retention',
  )
  expect(amount()).toHaveValue('3')
  expect(button('Load changes')).toBeEnabled()
})

it('requires another review if only the files changed', async () => {
  const { setNotice } = mount()
  vi.mocked(applyUploads).mockRejectedValueOnce({ code: 'conflict' })
  changeAmount('3')
  fireEvent.click(button('Review changes'))
  await waitFor(() =>
    expect(setNotice).toHaveBeenCalledWith('Uploads changed. Review changes again.'),
  )
  expect(amount()).toHaveValue('3')
  expect(button('Review changes')).toBeEnabled()
  expect(applyUploads).toHaveBeenCalledTimes(1)
})

it('does not open a late confirmation after leaving storage', async () => {
  const { unmount, confirmReview } = mount(upgrade)
  fireEvent.click(button('Set a period'))
  await act(async () => {
    fireEvent.click(button('Review changes'))
    unmount()
  })
  expect(confirmReview).not.toHaveBeenCalled()
  expect(applyUploads).not.toHaveBeenCalled()
})

it.each([
  ['saved', { ...forever.policy, period: { value: 9, unit: 'days' as const }, revision: '2' }],
  ['not saved', fresh.policy],
  ['changed by someone else', forever.policy],
])('checks an interrupted save after reconnecting: %s', async (outcome, policy) => {
  const props = {
    serverId: 'server',
    channelKinds: new Map(),
    recheck: vi.fn(),
    selectTab: vi.fn(),
    close: vi.fn(),
    refresh: vi.fn<StorageProps['refresh']>().mockResolvedValue(fresh),
    confirmReview: vi.fn<StorageProps['confirmReview']>().mockResolvedValue(true),
    setNotice: vi.fn(),
  }
  vi.mocked(applyUploads).mockReturnValue(new Promise(() => {}))
  const show = (connected: boolean, waiting: boolean, next = fresh.policy) => (
    <Retention
      {...props}
      connected={connected}
      waiting={waiting}
      overview={{ ...fresh, policy: next }}
    />
  )
  const ui = render(show(true, false))
  fireEvent.change(screen.getByLabelText('Retention amount'), { target: { value: '9' } })
  fireEvent.click(screen.getByRole('button', { name: 'Review changes' }))
  await waitFor(() => expect(applyUploads).toHaveBeenCalled())
  ui.rerender(show(false, true))
  expect(screen.getByRole('alert')).toHaveTextContent('Your changes may have been saved.')
  expect(screen.getByLabelText('Retention amount')).toHaveValue('9')
  expect(screen.getByLabelText('Retention amount')).toHaveAttribute('readonly')
  ui.rerender(show(true, false, policy))
  expect(screen.getByLabelText('Retention amount')).toHaveValue('9')
  if (outcome === 'saved') {
    expect(props.setNotice).toHaveBeenLastCalledWith('Changes saved')
    expect(screen.queryByRole('button', { name: 'Cancel' })).toBeNull()
  } else {
    expect(props.setNotice).not.toHaveBeenCalledWith('Changes saved')
    expect(await screen.findByRole('alert')).toHaveTextContent(
      outcome === 'not saved' ? 'Couldn’t save. Your changes are still here.' : 'Retention changed',
    )
  }
  expect(applyUploads).toHaveBeenCalledTimes(1)
})

it.each([true, false])(
  'stops a review when the connection drops (forever: %s)',
  async (forever) => {
    let answer!: (value: typeof review) => void
    vi.mocked(reviewUploads).mockReturnValueOnce(new Promise((resolve) => (answer = resolve)))
    const props = {
      serverId: 'server',
      channelKinds: new Map(),
      overview: fresh,
      recheck: vi.fn(),
      selectTab: vi.fn(),
      close: vi.fn(),
      refresh: vi.fn<StorageProps['refresh']>().mockResolvedValue(fresh),
      confirmReview: vi.fn<StorageProps['confirmReview']>().mockResolvedValue(true),
      setNotice: vi.fn(),
    }
    const show = (connected: boolean) => (
      <Retention {...props} connected={connected} waiting={false} />
    )
    const ui = render(show(true))
    if (forever) fireEvent.click(button('Forever'))
    else changeAmount('9')
    const save = () => button(forever ? 'Save retention' : 'Review changes')
    fireEvent.click(save())
    ui.rerender(show(false))
    ui.rerender(show(true))
    // Not busy with the review that was given up.
    expect(save()).toBeEnabled()
    expect(save()).not.toHaveAttribute('aria-disabled')
    await act(async () => answer(review))
    expect(props.confirmReview).not.toHaveBeenCalled()
    expect(applyUploads).not.toHaveBeenCalled()
    fireEvent.click(save())
    await waitFor(() => expect(applyUploads).toHaveBeenCalledTimes(1))
  },
)
