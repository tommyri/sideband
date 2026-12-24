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

it.each(['disconnected', 'timeout'])('keeps a change without an answer (%s)', async (code) => {
  const hook = mount()
  let reply: unknown
  await act(async () => {
    reply = await hook.result.current.send('a', () => Promise.reject({ code }))
  })
  expect(reply).toBeNull()
  expect(hook.result.current).toMatchObject({ saving: false, lost: 'a' })
  act(() => hook.result.current.settle())
  expect(hook.result.current.lost).toBeNull()
})

it('ignores a late answer and stops a change with several steps', async () => {
  const hook = mount()
  const upload = pending<void>()
  const second = vi.fn(async () => 1)
  let reply: unknown
  act(() => {
    void hook.result.current
      .send('a', async (live) => {
        await upload.promise
        live()
        return second()
      })
      .then((value) => {
        reply = value
      })
  })
  expect(hook.result.current.saving).toBe(true)
  hook.rerender({ connected: false })
  expect(hook.result.current).toMatchObject({ saving: false, lost: 'a' })
  hook.rerender({ connected: true })
  await act(async () => upload.resolve())
  expect(second).not.toHaveBeenCalled()
  expect(reply).toBeNull()
  expect(hook.result.current.lost).toBe('a')
})

it('compares values whatever the order of their keys', () => {
  expect(sameValue({ a: 1, b: [{ c: 2, d: null }] }, { b: [{ d: null, c: 2 }], a: 1 })).toBe(true)
  expect(sameValue([1, 2], [2, 1])).toBe(false)
  expect(sameValue({ a: undefined }, { b: undefined })).toBe(false)
  expect(sameValue({}, [])).toBe(false)
})
