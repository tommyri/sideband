import { act, cleanup, renderHook } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { PostingStatus } from '../../lib/generated/PostingStatus'
import { invokeBridge } from '../../lib/tauri'
import { receiveChatEvent } from '../chat/api'
import { usePostingStatus } from './usePostingStatus'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
const open: PostingStatus = {
  serverTime: 10000,
  timeoutUntil: null,
  slowModeUntil: null,
  reason: '',
}
const blocked = { ...open, timeoutUntil: 11000, reason: 'Private reason' }

beforeEach(() => {
  vi.useFakeTimers()
  vi.setSystemTime(20000)
  vi.mocked(invokeBridge).mockReset().mockResolvedValue(open)
})
afterEach(() => {
  cleanup()
  vi.useRealTimers()
})

it('expires both waits on the server schedule even with a skewed clock, without polling', async () => {
  vi.mocked(invokeBridge).mockResolvedValueOnce({ ...blocked, slowModeUntil: 13000 })
  const { result } = renderHook(() =>
    usePostingStatus('server', 'own', { channel: 'general', interval: 5 }),
  )
  await act(async () => {})
  expect(result.current).toMatchObject({
    timeoutUntil: 21000,
    reason: 'Private reason',
    slowUntil: 23000,
  })
  act(() => {
    receiveChatEvent({ serverId: 'server', occurredAtMs: 1, event: { kind: 'membersChanged' } })
    vi.advanceTimersByTime(1000)
  })
  expect(result.current).toMatchObject({ timeoutUntil: null, reason: '', slowUntil: 23000 })
  act(() => vi.advanceTimersByTime(2000))
  expect(result.current.slowUntil).toBeNull()
  expect(invokeBridge).toHaveBeenCalledTimes(1)
})

it('ignores other members and late replies after an early lift', async () => {
  let finish!: (value: PostingStatus) => void
  vi.mocked(invokeBridge).mockReturnValueOnce(
    new Promise((resolve) => {
      finish = resolve
    }),
  )
  const { result } = renderHook(() => usePostingStatus('server', 'own', { target: 'member' }))
  const changed = (serverId: string, user: string) =>
    receiveChatEvent({ serverId, occurredAtMs: 1, event: { kind: 'memberTimeoutChanged', user } })
  await act(async () => {
    changed('other', 'member')
    changed('server', 'someone')
    changed('server', 'member')
  })
  expect(invokeBridge).toHaveBeenCalledTimes(2)
  expect(result.current.ready).toBe(true)
  await act(async () => finish(blocked))
  expect(result.current).toMatchObject({ timeoutUntil: null, reason: '' })
})

it('scopes slow mode to the room and a private reason to the signed-in member', async () => {
  vi.mocked(invokeBridge).mockResolvedValueOnce({ ...blocked, slowModeUntil: 14000 })
  const { result, rerender } = renderHook(
    ({ user, room }) => usePostingStatus('server', user, { channel: room, interval: 5 }),
    { initialProps: { user: 'own', room: 'general' } },
  )
  await act(async () => {})
  rerender({ user: 'own', room: 'voice' })
  expect(result.current.slowUntil).toBeNull()
  expect(result.current.reason).toBe('Private reason')
  rerender({ user: 'other', room: 'general' })
  expect(result.current.reason).toBe('')
  expect(result.current.ready).toBe(false)
  await act(async () => {})
  expect(result.current.ready).toBe(true)
})
