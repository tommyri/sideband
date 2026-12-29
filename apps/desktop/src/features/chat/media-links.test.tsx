import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { BridgePreview } from '../../lib/generated/BridgePreview'
import { useDisplay } from '../display/preferences'
import { LinkCards } from './LinkCards'
import { MessageText } from './MessageText'
import { cardFace, provider } from './link-model'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(async () => []) }))
const writeText = vi.fn()
beforeEach(() => {
  writeText.mockReset().mockResolvedValue(undefined)
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } })
})
afterEach(() => {
  cleanup()
  vi.useRealTimers()
  useDisplay.setState({ linkPreviews: true })
})

type Details = NonNullable<BridgePreview['details']>
const card = (url: string, details: Partial<Details> = {}, title = 'Wharf'): BridgePreview => ({
  url,
  title,
  imageUrl: null,
  description: 'From the page',
  siteName: null,
  details: {
    author: null,
    handle: null,
    published: null,
    duration: null,
    count: null,
    images: 0,
    avatar: false,
    kind: null,
    quote: null,
    quoteAuthor: null,
    facts: [],
    starts: null,
    icon: false,
    landed: null,
    format: null,
    size: null,
    ...details,
  },
})
const face = (url: string, kind: string | null, more: Partial<Details> = {}) =>
  cardFace(card(url, { kind, ...more }), url, false, false)!

let id = 0
function show(content: string, previews: BridgePreview[]) {
  const place = { server: 's', conversation: 'c', message: `media-${id++}` }
  return render(
    <>
      <div data-testid="text">
        <MessageText
          place={place}
          previews={previews}
          content={content}
          members={new Map()}
          own=""
        />
      </div>
      <LinkCards {...place} content={content} previews={previews} />
    </>,
  )
}
const text = () => screen.getByTestId('text').textContent

it.each([
  ['https://northpier.bandcamp.com/album/lights', 'Bandcamp'],
  ['https://music.youtube.com/watch?v=dQw4w9WgXcQ', 'YouTube Music'],
  ['https://tidal.com/album/1', 'Tidal'],
  ['https://www.deezer.com/track/1', 'Deezer'],
  ['https://www.mixcloud.com/a/b/', 'Mixcloud'],
  ['https://podcasts.apple.com/us/podcast/id1', 'Apple Podcasts'],
  ['https://kick.com/quayradio', 'Kick'],
  ['https://dai.ly/x1', 'Dailymotion'],
  ['https://bandcamp.com.example.org/', 'bandcamp.com.example.org'],
  ['https://notbandcamp.com/', 'notbandcamp.com'],
])('names %s %s', (url, name) => expect(provider(new URL(url))).toBe(name))

it.each([
  [{ kind: 'album', author: 'North Pier', count: 10 }, 'North Pier · Album · 10 tracks'],
  [{ kind: 'playlist', count: 1 }, 'Playlist · 1 track'],
  [{ kind: 'song', author: 'North Pier' }, 'North Pier · Song'],
  [{ kind: 'mix', author: 'Owen Cole', duration: 3734 }, 'Owen Cole · Mix · 1:02:14'],
  [{ kind: 'show', author: 'Fjord Radio' }, 'Fjord Radio · Podcast'],
  [{ kind: 'episode', author: 'The Quay Hour', duration: 1526 }, 'The Quay Hour · Episode · 25:26'],
  [{ kind: 'channel' }, 'Channel'],
  [{ kind: 'stream', author: 'Bergen by Boat' }, 'Bergen by Boat · Stream'],
  [{ kind: 'recording', author: 'quayradio', duration: 12464 }, 'quayradio · Recording · 3:27:44'],
  [{ kind: 'video', author: 'Jules Meyer', duration: 188 }, 'Jules Meyer · 3:08'],
])('says what a link is: %o', (details, line) => {
  // Any site can have one, such as a PeerTube server.
  const url = 'https://video.example.org/w/1'
  const { container } = show(url, [card(url, details)])
  const shown = container.querySelector('.link-caption p')?.textContent?.replace(/\s+/g, ' ')
  expect(shown).toBe(line)
  expect(container.textContent).not.toMatch(/live now/i)
})

it('has a small card for a channel or a list, and a player only for a video', () => {
  const watch = 'https://www.youtube.com/watch?v=dQw4w9WgXcQ'
  expect(face(watch, 'video').layout).toBe('video')
  expect(face(watch, 'stream').layout).toBe('video')
  expect(face('https://www.youtube.com/@nordlysfilms', 'channel').layout).toBe('compact')
  expect(face('https://www.youtube.com/playlist?list=1', 'playlist').layout).toBe('compact')
  const short = 'https://tinyurl.com/film'
  expect(face(short, 'video', { landed: 'www.youtube.com' }).layout).toBe('video')
  expect(face(short, 'channel', { landed: 'www.youtube.com' }).layout).toBe('compact')
  // An article with a clip, or a post with a video, keeps its own card.
  expect(face('https://www.ted.com/talks/1', 'videoobject').layout).toBe('article')
  expect(face('https://bsky.app/profile/a/post/1', 'video').layout).toBe('post')
})

it('has a square picture for music and podcasts only', () => {
  expect(face('https://tidal.com/album/1', 'album').square).toBe(true)
  expect(face('https://feeds.example.org/a.rss', 'show').square).toBe(true)
  expect(face('https://open.spotify.com/playlist/1', 'playlist').square).toBe(true)
  expect(face('https://www.dailymotion.com/playlist/x1', 'playlist').square).toBe(false)
  expect(face('https://kick.com/quayradio', 'channel').square).toBe(false)
})

it('marks a feed and keeps what it says about itself', () => {
  const url = 'https://visitbergen.com/news.rss'
  const { container } = show(url, [card(url, { kind: 'feed' })])
  expect(container.querySelector('.link-source')?.textContent?.replace(/\s+/g, ' ')).toBe(
    'visitbergen.com · Feed',
  )
  expect(screen.getByText('From the page')).toBeInTheDocument()
})

const a = 'https://a.example/one'
const b = 'https://b.example/two'
const c = 'https://c.example/three'
const d = 'https://d.example/four'

it.each([
  ['a line below the words', `For the ferry ride.\n${a}`, [a], 'For the ferry ride.'],
  [
    'a paragraph of its own',
    `For the ferry ride.\n\n${a}\n\nSee you!`,
    [a],
    'For the ferry ride.\nSee you!',
  ],
  ['a line between others', `One\n${a}\nTwo`, [a], 'One\nTwo'],
  ['nothing but links', `${a} ${b}\n${c}`, [a, b, c], ''],
  ['the last of four links', `${a} ${b} ${c} ${d}`, [a, b, c], d],
  ['one link without a card', `${a}\n${b}`, [b], a],
  ['a fragment and a duplicate', `${a}#there\n${a}`, [a], ''],
])('leaves out links that have a card: %s', (_, content, urls, left) => {
  show(
    content,
    urls.map((url) => card(url)),
  )
  expect(text()!.replace(/\n+/g, '\n').trim()).toBe(left)
})

it.each([
  ['in a sentence', `I found ${a} for lunch.`],
  ['before a full stop', `${a}.`],
  ['in a list', `- ${a}`],
  ['in a quote', `> ${a}`],
  ['behind other words', `[the walk](${a})`],
  ['in a spoiler', `||${a}||`],
  ['in code', '`' + a + '`'],
])('keeps a link %s', (_, content) => {
  show(content, [])
  const before = screen.getByTestId('text').innerHTML
  expect(before).not.toBe('')
  cleanup()
  show(content, [card(a)])
  expect(screen.getByTestId('text').innerHTML).toBe(before)
})

it('never leaves out an address that leads somewhere else', () => {
  show(`[${a}](${b})`, [card(a), card(b)])
  expect(text()).toContain(a)
})

it('leaves out an invitation and a Nostr link on a line of their own', () => {
  const invite = 'https://chat.example.org/join#' + 'A'.repeat(22)
  show('Here’s the invite.\n' + invite, [])
  expect(text()!.trim()).toBe('Here’s the invite.')
  cleanup()
  const note = 'nostr:note1g7ss86px8qkf9ycvfexhpae0rmrlkenhytxsl7cz4trdper0mtwsv9vswr'
  show('Look\n' + note, [card(note)])
  expect(text()!.trim()).toBe('Look')
})

it('writes the link out again while its card is hidden or previews are off', () => {
  show(a, [card(a)])
  expect(text()).toBe('')
  fireEvent.click(screen.getByRole('button', { name: 'Hide link preview' }))
  expect(text()).toBe(a)
  fireEvent.click(screen.getByRole('button', { name: 'Show link preview' }))
  expect(text()).toBe('')
  act(() => useDisplay.setState({ linkPreviews: false }))
  expect(text()).toBe(a)
})

it('copies the link as it was shared and says so for a moment', async () => {
  vi.useFakeTimers()
  const shared = 'https://video.example.org/w/1?start=20s#comments'
  show(shared, [card('https://video.example.org/w/1?start=20s', { kind: 'video' })])
  const copy = screen.getByRole('button', { name: 'Copy link' })
  await act(async () => void fireEvent.click(copy))
  expect(screen.getByRole('status')).toHaveTextContent('Link copied')
  expect(writeText).toHaveBeenCalledExactlyOnceWith(shared)
  expect(copy).toHaveTextContent('Copied')
  act(() => vi.advanceTimersByTime(2100))
  expect(copy.textContent).toBe('')
})

it('says so when the link could not be copied', async () => {
  writeText.mockRejectedValue(new Error('Clipboard is blocked'))
  show(a, [card(a)])
  fireEvent.click(screen.getByRole('button', { name: 'Copy link' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('Clipboard is blocked')
})
