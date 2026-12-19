import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { approveFingerprint, connect, disconnect, getSnapshot } from '../../lib/api'
import type { AppEvent, ConnectResult, ServerSummary } from '../../lib/bindings'
import { refreshServers, useAppStore } from '../../store/app-store'
import { launch, openOnLaunch, stopLaunch, useLaunch, watchLaunch } from './launch'
import { useStartupPreference } from './preference'

vi.mock('../../lib/api', () => ({
  approveFingerprint: vi.fn(),
  connect: vi.fn(),
  disconnect: vi.fn(),
  getSnapshot: vi.fn(),
}))

function deferred<T>() {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => (resolve = done))
  return { promise, resolve }
}

const target = { serverId: 'night', profileId: 'primary', userId: 'member' }
const night: ServerSummary = {
  id: 'night',
  label: 'Night Shift',
  host: 'night.example',
  port: 443,
  httpsPort: 8443,
  unread: 12,
  profileUsername: 'someone-else',
  profileSelection: {
    defaultId: 'another',
    revision: 'r1',
    memberships: [
      { profileId: 'another', userId: 'other', name: 'Other' },
      { profileId: 'primary', userId: 'member', name: 'Tommy' },
    ],
  },
  status: { kind: 'disconnected' },
}
const day = { ...night, id: 'day', label: 'Day', host: 'day.example' }
const success: ConnectResult = { serverId: night.id, label: 'Night', status: { kind: 'connected' } }
const { select } = useStartupPreference.getState()
let unwatch: () => void

beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(disconnect).mockResolvedValue()
  vi.mocked(connect).mockResolvedValue(success)
  vi.mocked(getSnapshot).mockResolvedValue({ servers: [day, night] })
  useAppStore.setState({
    servers: [day, night],
    selectedServerId: day.id,
    events: [],
    connectOpen: false,
  })
  useLaunch.setState({ current: null, started: false })
  select(null)
  unwatch = watchLaunch()
})
afterEach(() => {
  unwatch()
  vi.restoreAllMocks()
})

it('never infers auto-connect from existing defaults or a setting changed mid-session', () => {
  openOnLaunch()
  select(target)
  expect(JSON.parse(localStorage.getItem('sideband.startup')!)).toEqual(target)
  openOnLaunch()
  expect(connect).not.toHaveBeenCalled()
  expect(useAppStore.getState().selectedServerId).toBe(day.id)
})

it('connects once with exactly the local choice, independently of the synced default', async () => {
  select(target)
  openOnLaunch()
  openOnLaunch()
  await vi.waitFor(() => expect(useLaunch.getState().current).toBeNull())
  expect(connect).toHaveBeenCalledExactlyOnceWith({
    host: night.host,
    port: night.port,
    httpsPort: night.httpsPort,
    profileId: target.profileId,
    mode: 'linkedProfile',
    inviteCode: '',
    username: '',
    startup: { userId: target.userId, attempt: expect.any(String) },
  })
  const { selectedServerId, servers } = useAppStore.getState()
  expect(selectedServerId).toBe(night.id)
  expect(servers[1]).toMatchObject({ status: success.status, unread: 12 })
  expect(servers[0]).toBe(day)
})

it.each(['removed server', 'removed profile', 'reused profile slot'])(
  'clears a %s on a complete directory read',
  async (reason) => {
    select(target)
    const changed = {
      ...night,
      profileSelection: {
        ...night.profileSelection!,
        memberships:
          reason === 'removed profile'
            ? []
            : [{ profileId: 'primary', userId: 'replacement', name: 'Tommy' }],
      },
    }
    vi.mocked(getSnapshot).mockResolvedValue({
      servers: reason === 'removed server' ? [day] : [day, changed],
    })
    await refreshServers()
    openOnLaunch()
    expect(useStartupPreference.getState().preferred).toBeNull()
    expect(localStorage.getItem('sideband.startup')).toBeNull()
    expect(connect).not.toHaveBeenCalled()
  },
)

it('a failed read or an optimistic connection summary does not erase a choice', async () => {
  select(target)
  vi.mocked(getSnapshot).mockRejectedValueOnce(new Error('unavailable'))
  await expect(refreshServers()).rejects.toThrow('unavailable')
  useAppStore.setState({ servers: [] })
  useAppStore.getState().addConnection(success, night)
  expect(useStartupPreference.getState().preferred).toEqual(target)
  await refreshServers()
  expect(useStartupPreference.getState().preferred).toEqual(target)
})

it('a manual invitation opened and closed before the directory arrives takes precedence', async () => {
  select(target)
  useAppStore.setState({ servers: [], selectedServerId: null })
  const { setConnectOpen } = useAppStore.getState()
  setConnectOpen(true)
  setConnectOpen(false)
  await refreshServers()
  openOnLaunch()
  expect(connect).not.toHaveBeenCalled()
})

it.each(['cancel', 'switch', 'invitation', 'disconnect', 'replace'])(
  'ignores both a late reply and another wake after %s',
  async (action) => {
    const pending = deferred<ConnectResult>()
    vi.mocked(connect).mockReturnValueOnce(pending.promise)
    select(target)
    openOnLaunch()
    const app = useAppStore.getState()
    const token = vi.mocked(connect).mock.calls[0]![0].startup!.attempt
    if (action === 'cancel') stopLaunch(true)
    if (action === 'switch') app.selectServer(day.id)
    if (action === 'invitation') app.setConnectOpen(true)
    if (action === 'replace') select({ ...target, serverId: day.id })
    if (action === 'disconnect') {
      const event: AppEvent = {
        serverId: night.id,
        occurredAtMs: 0,
        event: { kind: 'connection', status: { kind: 'disconnected' } },
      }
      app.receiveEvent(event)
    }
    pending.resolve(success)
    await pending.promise
    openOnLaunch()
    expect(connect).toHaveBeenCalledTimes(1)
    expect(disconnect).toHaveBeenCalledExactlyOnceWith(night.id, token)
    expect(useAppStore.getState().servers[1]!.status.kind).toBe('disconnected')
    if (action === 'switch') expect(useAppStore.getState().selectedServerId).toBe(day.id)
    if (action === 'invitation') expect(useAppStore.getState().connectOpen).toBe(true)
    if (action === 'cancel') expect(useLaunch.getState().current?.phase.kind).toBe('cancelled')
  },
)

it.each([
  ['profile_locked', 'locked'],
  ['timeout', 'trouble'],
  ['client', 'trouble'],
  ['server_9', 'trouble'],
  ['server_7', 'failure'],
  ['server_12', 'password'],
  ['server_13', 'password'],
  ['membership_missing', 'failure'],
])('stops on %s without an implicit retry or identity change', async (code, kind) => {
  select(target)
  vi.mocked(connect).mockRejectedValueOnce({ code })
  openOnLaunch()
  await vi.waitFor(() => expect(useLaunch.getState().current?.phase.kind).toBe(kind))
  openOnLaunch()
  expect(connect).toHaveBeenCalledTimes(1)
  expect(approveFingerprint).not.toHaveBeenCalled()
  expect(useStartupPreference.getState().preferred).toEqual(target)
  expect(useAppStore.getState().connectOpen).toBe(false)
})

it.each(['fingerprint_changed', 'certificate_validation'])(
  'stops on %s without approving or retrying',
  async (code) => {
    select(target)
    const review =
      code === 'fingerprint_changed'
        ? { fingerprint: 'ba'.repeat(32), previousFingerprint: '01'.repeat(32) }
        : {}
    vi.mocked(connect).mockRejectedValueOnce({ code, ...review })
    openOnLaunch()
    await vi.waitFor(() => expect(useLaunch.getState().current?.phase.kind).toBe('verify'))
    expect(approveFingerprint).not.toHaveBeenCalled()
    useAppStore.getState().selectServer(day.id)
    expect(connect).toHaveBeenCalledTimes(1)
    expect(useLaunch.getState().current).toBeNull()
  },
)

it('reports unavailable device storage without claiming the choice was saved', () => {
  vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
    throw new Error('blocked')
  })
  select(target)
  expect(useStartupPreference.getState().preferred).toBeNull()
  expect(useStartupPreference.getState().error).toMatch(/save the startup preference/)
})

it('pauses startup on a stale password and retries only the chosen membership', async () => {
  select(target)
  vi.mocked(connect).mockRejectedValueOnce({ code: 'server_13' })
  openOnLaunch()
  await vi.waitFor(() =>
    expect(useLaunch.getState().current?.phase).toEqual({ kind: 'password', problem: 'stale' }),
  )
  expect(connect).toHaveBeenCalledTimes(1)
  await launch(night, { serverPassword: 'replacement', rememberPassword: true })
  expect(connect).toHaveBeenLastCalledWith(
    expect.objectContaining({
      profileId: target.profileId,
      serverPassword: 'replacement',
      rememberPassword: true,
    }),
  )
  expect(useLaunch.getState().current).toBeNull()
})
