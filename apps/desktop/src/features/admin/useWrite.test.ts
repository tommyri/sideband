import { act, renderHook } from '@testing-library/react'
import { expect, it, vi } from 'vitest'
import { sameValue, useWrite } from './useWrite'

const mount = () =>
  renderHook(({ connected }) => useWrite<string>(connected), { initialProps: { connected: true } })
function pending<T>() {
  let resolve!: (value: T) => void
  let reject!: (error: unknown) => void
  const promise = new Promise<T>((yes, no) => {
    resolve = yes
    reject = no
  })
  return { promise, resolve, reject }
}

it('gives the answer, and passes on a refusal', async () => {
  const hook = mount()
  let reply: unknown
  await act(async () => {
    reply = await hook.result.current.send('a', async () => 1)
  })
  expect(reply).toEqual({ answer: 1 })
  await act(async () => {
    await expect(
      hook.result.current.send('b', () => Promise.reject({ code: 'conflict' })),
    ).rejects.toEqual({ code: 'conflict' })
  })
  expect(hook.result.current).toMatchObject({ saving: false, lost: null })
})

it.each(['disconnected', 'timeout', 'unanswered'])(
  'keeps a change without an answer (%s)',
  async (code) => {
    const hook = mount()
    let reply: unknown
    await act(async () => {
      reply = await hook.result.current.send('a', () => Promise.reject({ code }))
    })
    expect(reply).toBeNull()
    expect(hook.result.current).toMatchObject({ saving: false, lost: 'a' })
    act(() => hook.result.current.settle())
    expect(hook.result.current.lost).toBeNull()
  },
)

it('ignores a late answer', async () => {
  const hook = mount()
  const answer = pending<number>()
  let reply: unknown
  act(() => {
    void hook.result.current.send('a', () => answer.promise).then((value) => (reply = value))
  })
  expect(hook.result.current.saving).toBe(true)
  hook.rerender({ connected: false })
  expect(hook.result.current).toMatchObject({ saving: false, lost: 'a' })
  hook.rerender({ connected: true })
  await act(async () => answer.resolve(1))
  expect(reply).toBeNull()
  expect(hook.result.current.lost).toBe('a')
})

it('sends what was prepared, and nothing when the preparation was interrupted', async () => {
  const hook = mount()
  const request = vi.fn(async (change: string) => change)
  let reply: unknown
  await act(async () => {
    reply = await hook.result.current.send('a', request, async () => 'a with an image')
  })
  expect(reply).toEqual({ answer: 'a with an image' })
  request.mockClear()
  const upload = pending<string>()
  let failure: unknown
  act(() => {
    void hook.result.current.send('b', request, () => upload.promise).catch((e) => (failure = e))
  })
  hook.rerender({ connected: false })
  // Never sent, so there is nothing to compare.
  expect(hook.result.current).toMatchObject({ saving: false, lost: null })
  hook.rerender({ connected: true })
  await act(async () => upload.resolve('b with an image'))
  expect(request).not.toHaveBeenCalled()
  expect(failure).toEqual(new Error('Couldn’t save. Your changes are still here.'))
})

it('compares values whatever the order of their keys', () => {
  expect(sameValue({ a: 1, b: [{ c: 2, d: null }] }, { b: [{ d: null, c: 2 }], a: 1 })).toBe(true)
  expect(sameValue([1, 2], [2, 1])).toBe(false)
  expect(sameValue({ a: undefined }, { b: undefined })).toBe(false)
  expect(sameValue({}, [])).toBe(false)
})
