import '@testing-library/jest-dom/vitest'
import { cleanup, render, screen } from '@testing-library/react'
import { afterEach, expect, it } from 'vitest'
import type { ServerSummary } from '../lib/generated/ServerSummary'
import { useAppStore } from '../store/app-store'
import { ServerRail } from './ServerRail'

const server = (id: string, unread: number, otherUnread?: boolean, kind = 'connected') =>
  ({ id, label: id, unread, otherUnread, status: { kind } }) as unknown as ServerSummary

afterEach(() => {
  cleanup()
  useAppStore.setState({ servers: [] })
})

it('counts messages for you, marks other news with a dot and keeps the connection visible', () => {
  useAppStore.setState({
    servers: [
      server('Mentioned', 1, true),
      server('Busy', 0, true, 'reconnecting'),
      server('Quiet', 0),
      server('Many', 150),
    ],
  })
  render(<ServerRail />)
  const icon = (name: string) => screen.getByRole('button', { name })
  expect(icon('Mentioned').querySelector('.rail-unread')).toHaveTextContent('1')
  expect(icon('Mentioned').querySelector('.unread-marker')).toBeNull()
  expect(icon('Mentioned')).toHaveAccessibleDescription('connected, 1 message for you')
  expect(icon('Busy').querySelector('.rail-unread')).toBeNull()
  expect(icon('Busy').querySelector('.unread-marker')).not.toBeNull()
  expect(icon('Busy').querySelector('.status-dot.reconnecting')).not.toBeNull()
  expect(icon('Busy')).toHaveAccessibleDescription('reconnecting, Unread messages')
  expect(icon('Quiet').querySelector('.rail-unread, .unread-marker')).toBeNull()
  expect(icon('Quiet')).toHaveAccessibleDescription('connected')
  expect(icon('Many').querySelector('.rail-unread')).toHaveTextContent('99+')
})
