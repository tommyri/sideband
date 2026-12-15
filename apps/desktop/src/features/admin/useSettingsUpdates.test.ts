import { act, cleanup, renderHook } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { receiveChatEvent } from '../chat/api'
import { useSettingsUpdates } from './useSettingsUpdates'

type Resource = 'serverSettingsChanged' | 'reactionLimitsChanged'
const publish = (kind: Resource | 'resynced', serverId = 'a') =>
  receiveChatEvent({ serverId, event: { kind }, occurredAtMs: 0 })

function pendingRead() {
  let resolve!: (value: { revision: string }) => void
  const promise = new Promise<{ revision: string }>((done) => {
    resolve = done
  })
  return { promise, resolve }
}

function editor(kind: Resource) {
  const loaded = vi.fn()
  const failed = vi.fn()
  const read = vi.fn(async () => ({ revision: 'initial' }))
  const initialProps = { busy: false, dirty: false, revision: '', enabled: true }
  const hook = renderHook(
    (props) =>
      useSettingsUpdates({
        ...props,
        server: 'a',
        kind,
        read,
        revisionOf: (value) => value.revision,
        loaded,
        failed,
      }),
    { initialProps },
  )
  return {
    ...hook,
    read,
    loaded,
    failed,
    update: (props: Partial<typeof initialProps>) =>
      hook.rerender({ ...initialProps, revision: 'initial', ...props }),
  }
}
afterEach(cleanup)

it('updates only the matching resource and server, and preserves edits begun during a read', async () => {
  const identity = editor('serverSettingsChanged')
  const reactions = editor('reactionLimitsChanged')
  await act(async () => {})
  identity.update({})
  reactions.update({})
  const pending = pendingRead()
  identity.read.mockReturnValueOnce(pending.promise)
  act(() => {
    publish('serverSettingsChanged')
    publish('reactionLimitsChanged', 'b')
  })
  identity.update({ dirty: true })
  await act(async () => pending.resolve({ revision: 'mina' }))
  expect(identity.loaded).toHaveBeenCalledTimes(1)
  expect(identity.result.current.newer).toEqual({ revision: 'mina' })
  expect(reactions.read).toHaveBeenCalledTimes(1)
  reactions.read.mockResolvedValueOnce({ revision: 'new limits' })
  await act(async () => publish('reactionLimitsChanged'))
  expect(reactions.loaded).toHaveBeenLastCalledWith({ revision: 'new limits' })
  act(() => identity.result.current.apply(identity.result.current.newer!))
  expect(identity.loaded).toHaveBeenLastCalledWith({ revision: 'mina' })
  expect(identity.result.current.newer).toBeNull()
})

it('waits for a save reply, ignores its echo and recovers missed changes on resync', async () => {
  const ui = editor('reactionLimitsChanged')
  await act(async () => {})
  ui.update({ busy: true, dirty: true })
  ui.read.mockResolvedValueOnce({ revision: 'saved' })
  act(() => publish('reactionLimitsChanged'))
  expect(ui.read).toHaveBeenCalledTimes(1)
  await act(async () => ui.update({ revision: 'saved', dirty: true }))
  expect(ui.read).toHaveBeenCalledTimes(2)
  expect(ui.loaded).toHaveBeenCalledTimes(1)
  expect(ui.result.current.newer).toBeNull()
  ui.read.mockResolvedValueOnce({ revision: 'later' })
  await act(async () => publish('resynced'))
  expect(ui.result.current.newer).toEqual({ revision: 'later' })
})

it('ignores stale reads, including replies after a permission change', async () => {
  const ui = editor('serverSettingsChanged')
  await act(async () => {})
  ui.update({})
  const slow = pendingRead()
  ui.read.mockReturnValueOnce(slow.promise).mockResolvedValueOnce({ revision: 'latest' })
  act(() => publish('serverSettingsChanged'))
  await act(async () => publish('serverSettingsChanged'))
  await act(async () => slow.resolve({ revision: 'old' }))
  expect(ui.loaded).toHaveBeenLastCalledWith({ revision: 'latest' })
  const denied = pendingRead()
  ui.read.mockReturnValueOnce(denied.promise)
  act(() => publish('resynced'))
  ui.update({ enabled: false })
  await act(async () => {
    denied.resolve({ revision: 'private' })
    publish('serverSettingsChanged')
  })
  expect(ui.loaded).toHaveBeenCalledTimes(2)
  expect(ui.read).toHaveBeenCalledTimes(4)
})
