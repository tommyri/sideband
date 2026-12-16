import { cleanup, fireEvent, render } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import type { ServerView } from '../../lib/generated/ServerView'
import { openChatLink } from '../chat/api'
import { WelcomeContent } from './WelcomeContent'
import { type Page, webLink } from './model'
import { eventInstant, wallTime } from './time'

vi.mock('../chat/api', () => ({ openChatLink: vi.fn(async () => {}), errorText: String }))
afterEach(cleanup)
const server = { label: 'Night Shift' } as ServerSummary
const view = (username: string) =>
  ({
    ownIdentity: { username },
    channels: [{ id: 'chat', name: 'Green Room', kind: 3, roomChat: true }],
  }) as ServerView
const page: Page = {
  accent: 'sand',
  cover: null,
  announcement: null,
  greeting: 'Hello **{{username}}** at {{server_name}}',
  shortcuts: ['secret', 'chat'],
  order: ['introduction', 'announcement', 'shortcuts', 'text', 'links'],
  sections: {
    text: {
      kind: 'text',
      body: [
        '# Coding',
        '## Basics',
        '*italic* ~~strike~~',
        '- first',
        '- second',
        '',
        '1. ordered',
        '',
        '> quote',
        '',
        '---',
        '`{{username}}`',
        '',
        '```',
        '{{server_name}}',
        '```',
        '[Docs](https://example.org/{{username}})',
        '[ignore](javascript:alert(1))',
        '<script>alert(0)</script>',
        '',
        '![never](https://example.org/image.png)',
      ].join('\n'),
    },
    links: {
      kind: 'resources',
      buttons: [{ label: 'Handbook', url: 'https://example.org/guide' }],
    },
  },
}
it('expands reader names as text after parsing and leaves code and destinations alone', () => {
  const props = { page, server, author: null, coverImage: null, openChat: vi.fn() }
  const name = '[do not link](https://example.org)'
  const { container, rerender } = render(<WelcomeContent {...props} view={view(name)} />)
  expect(container.querySelector('strong')?.textContent).toBe(name)
  expect(container.querySelector('header p')?.textContent).toBe('Hello ' + name + ' at Night Shift')
  expect(container.querySelectorAll('img, script, iframe')).toHaveLength(0)
  expect(container.querySelectorAll('a')).toHaveLength(1)
  expect(decodeURI(container.querySelector('a')!.href)).toBe('https://example.org/{{username}}')
  for (const selector of ['h3', 'h4', 'em', 'del', 'ol', 'ul', 'blockquote', 'hr', 'pre code'])
    expect(container.querySelector(selector)).toBeTruthy()
  expect(container.querySelector('code')?.textContent).toBe('{{username}}')
  expect(container.querySelector('pre')?.textContent?.trim()).toBe('{{server_name}}')
  rerender(<WelcomeContent {...props} view={view('maya')} />)
  expect(container.querySelector('strong')?.textContent).toBe('maya')
})

it('does nothing in preview and opens only visible chats or explicit links on the published page', () => {
  const openChat = vi.fn()
  const props = { page, server, author: null, coverImage: null, view: view('maya') }
  const { container, getByText, rerender } = render(<WelcomeContent {...props} />)
  expect(container.textContent).not.toContain('secret')
  for (const label of ['Docs', 'Handbook', 'Green Room chat']) fireEvent.click(getByText(label))
  expect(openChatLink).not.toHaveBeenCalled()
  expect(container.querySelector('a[href]')).toBeNull()
  rerender(<WelcomeContent {...props} openChat={openChat} />)
  fireEvent.click(getByText('Green Room chat'))
  expect(openChat).toHaveBeenCalledWith('chat')
  expect(openChatLink).not.toHaveBeenCalled()
  fireEvent.click(getByText('Handbook'))
  expect(openChatLink).toHaveBeenCalledWith('https://example.org/guide')
})
it('keeps the published order and offers one visible general text channel', () => {
  const openChat = vi.fn()
  const current = view('maya')
  const general = { ...current.channels[0]!, id: 'text', name: 'general', kind: 2, roomChat: false }
  const props = {
    page: { ...page, shortcuts: ['chat', 'text'] },
    server,
    author: null,
    coverImage: null,
    view: { ...current, channels: [...current.channels, general] },
  }
  const { getByText, rerender, getByRole, queryByText } = render(<WelcomeContent {...props} />)
  const button = () => getByText('Open #general') as HTMLButtonElement
  expect(button().disabled).toBe(true)
  rerender(<WelcomeContent {...props} openChat={openChat} />)
  expect(getByRole('region', { name: 'Shortcuts' }).lastElementChild).toBe(button())
  fireEvent.click(button())
  expect(openChat).toHaveBeenCalledWith('text')

  rerender(<WelcomeContent {...props} openChat={openChat} page={page} />)
  expect(getByRole('region', { name: 'Shortcuts' }).firstElementChild).toBe(button())
  rerender(
    <WelcomeContent
      {...props}
      openChat={openChat}
      view={{ ...current, channels: [{ ...general, kind: 3, roomChat: true }] }}
    />,
  )
  expect(queryByText('Open #general')).toBeNull()
  expect(getByText('general chat')).toBeDefined()
  rerender(<WelcomeContent {...props} openChat={openChat} view={current} />)
  expect(queryByText('Open #general')).toBeNull()
  expect(openChat).toHaveBeenCalledTimes(1)
})

it('only accepts complete HTTP(S) destinations without credentials', () => {
  for (const url of [
    'javascript:alert(1)',
    '//example.org',
    'https:example.org',
    'file:///x',
    'http://a:b@example.org',
    'https://x\nx',
    'https://example.org/' + 'x'.repeat(2048),
  ])
    expect(webLink(url)).toBe('')
  expect(webLink('https://example.org')).toBe('https://example.org/')
})
it('round-trips the event instant across zones and calendar days', () => {
  const instant = eventInstant('2026-12-18', '20:00', 'Europe/Oslo')!
  expect(instant).toBe(Date.UTC(2026, 11, 18, 19))
  expect(wallTime(instant, 'America/New_York')).toEqual({ date: '2026-12-18', time: '14:00' })
  expect(wallTime(instant, 'Asia/Tokyo')).toEqual({ date: '2026-12-19', time: '04:00' })
  expect(eventInstant('2026-12-19', '04:00', 'Asia/Tokyo')).toBe(instant)
})
it('rejects both clock transitions, invalid calendar dates and invalid zones', () => {
  for (const date of ['2026-03-29', '2026-10-25', '2026-02-29'])
    expect(eventInstant(date, '02:30', 'Europe/Oslo')).toBeNull()
  expect(eventInstant('2026-12-18', '20:00', 'Unknown/Zone')).toBeNull()
  expect(eventInstant('2026-10-25', '02:30', 'UTC')).toBe(Date.UTC(2026, 9, 25, 2, 30))
})
