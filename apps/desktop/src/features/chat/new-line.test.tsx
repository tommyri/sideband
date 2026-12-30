import '@testing-library/jest-dom/vitest'
import { act, cleanup, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
import { useNewLine } from './useNewLine'

const from = (authorId: string, ...ids: string[]) =>
  ids.map((id) => ({ id, authorId, deleted: false })) as BridgeMessage[]

let focused = true
let list = { scrollHeight: 200, scrollTop: 0, lineTop: 50 }
const reading = { current: { end: true } }

function List(props: { messages: BridgeMessage[]; lastRead?: string | null; latest?: boolean }) {
  const { messages, lastRead = '01', latest = true } = props
  const index = useNewLine({
    messages,
    own: 'me',
    lastRead,
    latest,
    settled: true,
    viewing: false,
    scroll,
    reading,
  })
  return (
    <>
      {messages.map((m, i) => (
        <p key={m.id}>
          {i === index && <span className="chat-unread">New messages above {m.id}</span>}
        </p>
      ))}
    </>
  )
}
// One list for all renders, measured from `list` above.
const element = document.createElement('div')
const scroll = { current: element }
const line = () => screen.queryByText(/New messages/)?.textContent ?? null
const wait = (ms: number) => act(() => vi.advanceTimersByTime(ms))

beforeEach(() => {
  vi.useFakeTimers()
  focused = true
  list = { scrollHeight: 200, scrollTop: 0, lineTop: 50 }
  reading.current.end = true
  vi.spyOn(document, 'hasFocus').mockImplementation(() => focused)
  Object.defineProperties(element, {
    scrollHeight: { get: () => list.scrollHeight, configurable: true },
    scrollTop: { get: () => list.scrollTop, configurable: true },
    clientHeight: { get: () => 200, configurable: true },
  })
  element.getBoundingClientRect = () => ({ top: 0, bottom: 200 }) as DOMRect
  element.querySelector = () =>
    ({ getBoundingClientRect: () => ({ top: list.lineTop, bottom: list.lineTop + 20 }) }) as never
})
afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
  vi.useRealTimers()
})

it('goes away a moment after the line and the newest message were seen', () => {
  render(<List messages={from('mina', '01', '02', '03')} />)
  expect(line()).toBe('New messages above 02')
  wait(2500)
  expect(line()).not.toBeNull()
  wait(1000)
  expect(line()).toBeNull()
})

it('waits for the window to have focus', () => {
  focused = false
  render(<List messages={from('mina', '01', '02')} />)
  wait(60_000)
  expect(line()).not.toBeNull()
  focused = true
  wait(3500)
  expect(line()).toBeNull()
})

it('waits until the reader has seen the line and come back to the newest message', () => {
  list = { scrollHeight: 1000, scrollTop: 800, lineTop: -300 }
  render(<List messages={from('mina', '01', '02', '03')} />)
  wait(60_000)
  expect(line()).not.toBeNull()
  list = { scrollHeight: 1000, scrollTop: 400, lineTop: 100 }
  wait(60_000)
  expect(line()).not.toBeNull()
  list = { scrollHeight: 1000, scrollTop: 800, lineTop: -300 }
  wait(3500)
  expect(line()).toBeNull()
})

it('does not mark a message the reader watches arrive', () => {
  const { rerender } = render(<List messages={from('mina', '01')} />)
  rerender(<List messages={from('mina', '01', '02')} />)
  expect(line()).toBeNull()
  // Away: the first one missed is marked, not the one watched before.
  focused = false
  rerender(<List messages={from('mina', '01', '02', '03')} />)
  rerender(<List messages={from('mina', '01', '02', '03', '04')} />)
  expect(line()).toBe('New messages above 03')
})

it('marks a message that arrives while the reader is further up', () => {
  const { rerender } = render(<List messages={from('mina', '01')} />)
  reading.current.end = false
  rerender(<List messages={from('mina', '01', '02')} />)
  expect(line()).toBe('New messages above 02')
})

it('marks what was missed while the connection was away', () => {
  const { rerender } = render(<List messages={from('mina', '01')} />)
  rerender(<List messages={from('mina', '01')} latest={false} />)
  rerender(<List messages={from('mina', '01', '02', '03')} />)
  expect(line()).toBe('New messages above 02')
})

it('goes away at once when the reader posts, and never marks their own message', () => {
  const messages = from('mina', '01', '02')
  const { rerender } = render(<List messages={messages} />)
  expect(line()).not.toBeNull()
  rerender(<List messages={[...messages, ...from('me', '03')]} />)
  expect(line()).toBeNull()
})
