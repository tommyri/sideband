import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { ServerHome } from './ServerHome'
import { ServerRail } from '../../components/ServerRail'
import { useAppStore } from '../../store/app-store'
import type { ServerSummary } from '../../lib/generated/ServerSummary'

const bridge = vi.hoisted(() => ({
  invoke: vi.fn<(command: string, args?: Record<string, unknown>) => Promise<unknown>>(),
}))
vi.mock('../../lib/tauri', () => ({
  isTauri: () => true,
  invokeBridge: (command: string, args?: Record<string, unknown>) => bridge.invoke(command, args),
}))

const friday: ServerSummary = {
  id: 'fridaygames.example:443',
  label: 'Friday Games',
  host: 'fridaygames.example',
  port: 443,
  httpsPort: 443,
  nameSyncs: true,
  unread: 0,
  status: { kind: 'connected' },
}
let saved: ServerSummary[] = []
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  saved = [friday]
  bridge.invoke.mockReset()
  bridge.invoke.mockImplementation(async (command, args) => {
    if (command === 'rename_server') {
      const name = args?.name as string | null
      saved = saved.map((s) =>
        s.id === args?.serverId ? { ...s, localName: name ?? undefined } : s,
      )
      return undefined
    }
    if (command === 'get_snapshot') return { servers: saved }
    return new Promise(() => {})
  })
  useAppStore.setState({ servers: saved, selectedServerId: friday.id })
})
afterEach(cleanup)

it('renames from the server menu and keeps the server name as a subtitle', async () => {
  render(<ServerHome />)
  fireEvent.click(screen.getByRole('button', { name: 'Server menu for Friday Games' }))
  fireEvent.click(screen.getByRole('menuitem', { name: 'Rename…' }))
  const field = screen.getByRole('textbox', { name: 'Name' })
  expect(field).toHaveAttribute('placeholder', 'Friday Games')
  expect(screen.getByText(/It syncs to your paired devices/)).toBeInTheDocument()
  expect(screen.queryByRole('button', { name: 'Use server name' })).toBeNull()
  fireEvent.change(field, { target: { value: '  Tuesday crew  ' } })
  fireEvent.click(screen.getByRole('button', { name: 'Save' }))
  await waitFor(() =>
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Tuesday crew'),
  )
  expect(bridge.invoke).toHaveBeenCalledWith('rename_server', {
    serverId: friday.id,
    name: 'Tuesday crew',
  })
  expect(screen.getByText('Friday Games · fridaygames.example:443')).toBeInTheDocument()
  expect(screen.queryByRole('dialog')).toBeNull()
})

it('returns to the server name with an empty field or Use server name', async () => {
  saved = [{ ...friday, localName: 'Tuesday crew' }]
  useAppStore.setState({ servers: saved })
  render(<ServerHome />)
  fireEvent.click(screen.getByRole('button', { name: 'Server menu for Tuesday crew' }))
  fireEvent.click(screen.getByRole('menuitem', { name: 'Rename…' }))
  expect(screen.getByRole('textbox', { name: 'Name' })).toHaveValue('Tuesday crew')
  fireEvent.click(screen.getByRole('button', { name: 'Use server name' }))
  await waitFor(() =>
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Friday Games'),
  )
  expect(bridge.invoke).toHaveBeenCalledWith('rename_server', { serverId: friday.id, name: null })

  fireEvent.click(screen.getByRole('button', { name: 'Server menu for Friday Games' }))
  fireEvent.click(screen.getByRole('menuitem', { name: 'Rename…' }))
  fireEvent.change(screen.getByRole('textbox', { name: 'Name' }), { target: { value: '   ' } })
  fireEvent.submit(screen.getByRole('textbox', { name: 'Name' }).closest('form')!)
  // Saving the name it already has closes without writing anything.
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  expect(bridge.invoke).toHaveBeenCalledTimes(2)
})

it('explains that a name for a password-only server stays on this computer', () => {
  useAppStore.setState({ servers: [{ ...friday, nameSyncs: undefined }] })
  render(<ServerHome />)
  fireEvent.click(screen.getByRole('button', { name: 'Server menu for Friday Games' }))
  fireEvent.click(screen.getByRole('menuitem', { name: 'Rename…' }))
  expect(screen.getByText(/stays on this computer/)).toBeInTheDocument()
})

it('opens a rename menu from the rail without changing what a click does', () => {
  const other = { ...friday, id: 'other:443', label: 'Night Shift', host: 'other' }
  useAppStore.setState({
    servers: [{ ...friday, localName: 'Tuesday crew' }, other],
    selectedServerId: other.id,
  })
  render(<ServerRail />)
  const icon = screen.getByRole('button', { name: 'Tuesday crew' })
  expect(icon).toHaveTextContent('TC')
  fireEvent.click(icon)
  expect(useAppStore.getState().selectedServerId).toBe(friday.id)
  expect(screen.queryByRole('menu')).toBeNull()

  fireEvent.contextMenu(icon)
  fireEvent.click(screen.getByRole('menuitem', { name: 'Rename…' }))
  expect(screen.getByRole('textbox', { name: 'Name' })).toHaveValue('Tuesday crew')
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
  expect(screen.queryByRole('dialog')).toBeNull()

  fireEvent.keyDown(screen.getByRole('button', { name: 'Night Shift' }), {
    key: 'F10',
    shiftKey: true,
  })
  expect(screen.getByRole('menu')).toBeInTheDocument()
})

it('keeps the name when a reconnect refreshes the server name', () => {
  useAppStore.setState({ servers: [{ ...friday, localName: 'Tuesday crew' }] })
  act(() =>
    useAppStore.getState().applyReconnectResult({
      serverId: friday.id,
      label: 'Friday Games (renamed)',
      status: { kind: 'connected' },
    }),
  )
  expect(useAppStore.getState().servers[0]).toMatchObject({
    label: 'Friday Games (renamed)',
    localName: 'Tuesday crew',
  })
})
