import { beforeEach, expect, it, vi } from 'vitest'
import { listenForAppLinks } from './app-links'

const { listen, current } = vi.hoisted(() => ({ listen: vi.fn(), current: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({ listen }))
vi.mock('../../lib/tauri', () => ({ invokeBridge: current }))

const invite = 'sideband://join?address=games.example#p.Qj5aBXoMRZ0rjx2-D4_Gww'
const pair = 'sideband://pair?relay=relay.example#ABCD'

beforeEach(() => vi.resetAllMocks())

it('does not replay stale startup data after a second launch', async () => {
  const stop = vi.fn()
  const received = vi.fn()
  listen.mockResolvedValue(stop)
  current.mockImplementation(async () => {
    expect(listen.mock.calls[0]![0]).toBe('deep-link://new-url')
    listen.mock.calls[0]![1]({ payload: [invite] })
    return pair
  })
  const cleanup = await listenForAppLinks(received)
  expect(received).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({
      kind: 'invite',
      invitation: expect.objectContaining({ address: 'games.example' }),
    }),
  )
  cleanup?.()
  expect(stop).toHaveBeenCalledOnce()
})

it('accepts live pairing after a failed cold read and never echoes an invalid join URL', async () => {
  listen.mockResolvedValue(vi.fn())
  current.mockRejectedValue(new Error())
  const received = vi.fn()
  await listenForAppLinks(received)
  listen.mock.calls[0]![1]({
    payload: [
      'sideband://elsewhere',
      'sideband://pair?relay=invalid',
      'sideband://join?address=games.example#s.private',
      pair,
    ],
  })
  expect(received.mock.calls).toEqual([
    [{ kind: 'invalid', value: null }],
    [{ kind: 'pair', value: pair }],
  ])
})

it('still checks a cold invitation if live registration fails', async () => {
  listen.mockRejectedValue(new Error())
  current.mockResolvedValue(invite)
  const received = vi.fn()
  await listenForAppLinks(received)
  expect(received).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ kind: 'invite' }))
})
