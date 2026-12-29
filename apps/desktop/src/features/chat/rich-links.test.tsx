import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { sendMessage } from '../../lib/api'
import { invokeBridge } from '../../lib/tauri'
import { Composer } from './Composer'
import { RichMessage } from './RichMessage'
import { fit, plate } from './artwork'
import { LinkCards } from './LinkCards'
import { timeFormats } from '../display/time'
import {
  cardFace,
  factLine,
  messageCards,
  previewLinks,
  provider,
  publishedLabel,
  startLabel,
  suppressLinks,
  thumbnailSize,
  timeLabel,
  youtube,
} from './link-model'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(async () => []) }))
vi.mock('../../lib/api', () => ({ sendMessage: vi.fn(async () => 'sent') }))
afterEach(() => {
  cleanup()
  vi.clearAllMocks()
})

const example = 'https://example.org/place'
const video = 'https://youtu.be/5bGjW7d37oE?t=2m14s'
const maps = 'https://maps.app.goo.gl/6Xv3'
const invite = 'https://chat.example.org/join#' + 'A'.repeat(22)
const card = (url: string) => ({
  url,
  title: 'Wharf',
  imageUrl: null,
  description: null,
  siteName: 'YouTube',
})

it('only embeds known video identifiers at a validated start time', () => {
  const clip = youtube(new URL(video))
  expect(clip?.player).toBe(
    'https://www.youtube-nocookie.com/embed/5bGjW7d37oE?start=134&playsinline=1',
  )
  expect(timeLabel(clip!.start)).toBe('2:14')
  expect(timeLabel(3601)).toBe('1:00:01')
  expect(youtube(new URL('https://youtu.be.evil.org/5bGjW7d37oE'))).toBeUndefined()
  expect(youtube(new URL('https://www.youtube.com/watch?v=bad%2Fpath'))).toBeUndefined()
  expect(provider(new URL(example))).toBe('example.org')
  expect(provider(new URL('https://www.google.com/maps/place/Bergen'))).toBe('Google Maps')
})

it('keeps the original destination, ignores stale cards and uses message order', () => {
  const text = 'Look ' + example + '#harbour, ' + maps + ' ' + example
  const cards = messageCards(text, [card(maps), card(video), card(example)])
  expect(cards.map((c) => c.href)).toEqual([example + '#harbour', maps])
  expect(previewLinks('https://user:secret@example.org <' + maps + '>')).toEqual([])
})

it('suppresses every duplicate and includes the next eligible URL in the draft', () => {
  const fourth = 'https://bsky.app/profile/liv.test'
  const text = [example, video, maps, example + '#pier', fourth].join(' ')
  expect(previewLinks(text).map((x) => x.raw)).toEqual([example, video, maps])
  expect(previewLinks(text, [example]).map((x) => x.raw)).toEqual([example, video, maps, fourth])
  const sent = suppressLinks(text, [example])
  expect(sent).toBe(['<' + example + '>', video, maps, '<' + example + '#pier>', fourth].join(' '))
  expect(previewLinks(sent).map((x) => x.raw)).toEqual([video, maps, fourth])
})

it('builds a local invitation without revealing its fragment on the card', () => {
  const { container } = render(
    <LinkCards server="s" message="invite" conversation="c" content={invite} previews={[]} />,
  )
  expect(screen.getByRole('button', { name: 'View invite' })).toBeInTheDocument()
  expect(container.innerHTML).not.toContain('A'.repeat(22))
  expect(invokeBridge).not.toHaveBeenCalled()
})

it('restores keyboard focus to the same card', () => {
  render(
    <LinkCards server="s" message="m2" conversation="c" content={maps} previews={[card(maps)]} />,
  )
  fireEvent.click(screen.getByRole('button', { name: 'Hide link preview' }))
  const restore = screen.getByRole('button', { name: 'Show link preview' })
  expect(restore).toHaveFocus()
  fireEvent.click(restore)
  expect(screen.getByRole('button', { name: 'Wharf' })).toHaveFocus()
})

it('does no lookup while composing and sends the selected opt-out after undo', async () => {
  render(
    <Composer
      server="s"
      channel="c"
      disabled={false}
      canAttach
      draftIdentity="rich-links"
      target={null}
      cancel={() => {}}
      sent={() => {}}
    />,
  )
  const input = screen.getByRole('textbox', { name: 'Message' })
  fireEvent.change(input, { target: { value: 'Meet here ' + maps } })
  const remove = () => fireEvent.click(screen.getByRole('button', { name: 'Remove preview' }))
  remove()
  fireEvent.click(screen.getByRole('button', { name: 'Undo' }))
  remove()
  const calls = vi.mocked(invokeBridge).mock.calls
  expect(calls.every(([kind]) => kind === 'get_emoji' || kind === 'chat_action')).toBe(true)
  expect(JSON.stringify(calls)).not.toContain(maps)
  fireEvent.click(screen.getByRole('button', { name: 'Send' }))
  await waitFor(() =>
    expect(sendMessage).toHaveBeenCalledWith(
      expect.objectContaining({ content: 'Meet here <' + maps + '>' }),
    ),
  )
})

it('renders native notes with the original destination and keeps opt-outs clickable', () => {
  const note = 'nostr:note1g7ss86px8qkf9ycvfexhpae0rmrlkenhytxsl7cz4trdper0mtwsv9vswr'
  const ref = 'nostr:npub180cvv07tjdrrgpa0j7j7tmnyl2yr6yr7l8j4s3evf6u64th6gkwsyjh6w6'
  const route = 'https://nostrudel.ninja/#/u/' + ref.slice(6)
  const profile = card(route.replace('#/', ''))
  expect(messageCards(route, [profile])[0]?.href).toBe(route)
  const content = [note, note.toUpperCase(), ref, example].join(' ')
  expect(previewLinks(content).map((x) => x.site)).toEqual(['Nostr', 'Nostr', 'example.org'])
  expect(previewLinks(suppressLinks(content, [note])).map((x) => x.raw)).toEqual([ref, example])
  expect(
    previewLinks('nostr:nsec1secret nostr:ncryptsec1bad nostr://unsafe.test nostr:note1bad'),
  ).toEqual([])
  render(
    <>
      <RichMessage content={'See ' + note + ' and <' + ref + '>'} members={new Map()} own={null} />
      <LinkCards
        server="s"
        conversation="c"
        message="n"
        content={content}
        previews={[card(note)]}
      />
    </>,
  )
  expect(screen.getByText('Nostr')).toBeInTheDocument()
  expect(screen.getAllByRole('link')).toHaveLength(2)
  expect(invokeBridge).not.toHaveBeenCalled()
  fireEvent.click(screen.getByRole('button', { name: 'Wharf' }))
  expect(invokeBridge).toHaveBeenCalledWith('open_chat_link', { url: note })
  fireEvent.click(screen.getByRole('link', { name: ref }))
  expect(invokeBridge).toHaveBeenCalledWith('open_chat_link', { url: ref })
})

it('asks for a picture as wide as its place on the screen', () => {
  const size = (compact: boolean, beside: boolean, slot: number) =>
    [false, true].map((dense) => thumbnailSize({ compact, beside, slot, dense }))
  expect(size(true, false, 0)).toEqual(['small', 'small'])
  expect(size(false, false, 0)).toEqual(['medium', 'large'])
  expect(size(false, true, 0)).toEqual(['medium', 'medium'])
  expect(size(false, true, 2)).toEqual(['small', 'medium'])
})

it('puts a logo on the plate that makes it readable', () => {
  const picture = (clear: number, colour: number[]) =>
    Array.from({ length: 100 }, (_, i) => (i < clear ? [0, 0, 0, 0] : [...colour, 255])).flat()
  expect(plate(picture(60, [20, 24, 30]))).toBe('light')
  expect(plate(picture(60, [250, 250, 250]))).toBe('dark')
  // Rounded corners and an empty picture are left as they are.
  expect(plate(picture(1, [20, 24, 30]))).toBeUndefined()
  expect(plate(picture(100, []))).toBeUndefined()
})

it('never stretches a picture to more than twice its size', () => {
  const shown = (naturalWidth: number) =>
    fit({ naturalWidth, clientWidth: 490 } as HTMLImageElement, false)
  expect(shown(120)).toBe('small')
  expect(shown(245)).toBeUndefined()
  expect(shown(1040)).toBeUndefined()
})

const details = {
  author: null,
  handle: null,
  published: null,
  duration: null,
  count: null,
  images: 1,
  avatar: false,
  kind: null,
  quote: null,
  quoteAuthor: null,
  facts: [] as string[],
  starts: null,
  icon: false,
  landed: null,
  format: null,
  size: null,
}

it('shows when an event starts at the venue, and online events in the time of the reader', () => {
  const time = timeFormats('24-hour')
  const year = new Date().getFullYear()
  const label = (value: string, online = false) => startLabel(value, online, time)
  const evening = `${year}-06-12T20:00:00`
  const written = label(evening)
  expect(written).toMatch(/12 Jun, 20:00$/)
  // Tokyo and Hawaii are never the same as the zone the tests run in.
  expect(label(evening + '+09:00')).toBe(written + ' UTC+9')
  expect(label(evening + '-1000')).toBe(written + ' UTC−10')
  expect(label(evening + '-03:30')).toBe(written + ' UTC−3:30')
  expect(label(evening + '+00:00')).toBe(written + ' UTC')
  const own = new Date(evening + '+09:00')
  const ahead = -own.getTimezoneOffset() / 60
  const zone = ahead ? `UTC${ahead < 0 ? '−' : '+'}${Math.abs(ahead)}` : 'UTC'
  expect(label(evening + '+09:00', true)).toContain(time.clock.format(own) + ' ' + zone)
  expect(label(`${year}-06-12T11:00Z`)).toContain(time.clock.format(own) + ' ' + zone)
  expect(label(`${year}-06-12`)).toMatch(/12 Jun$/)
  expect(label(`${year + 2}-06-12`)).toContain(String(year + 2))
  for (const bad of ['', '12 June', `${year}-13-40`, `${year}-06-12T99:99`])
    expect(label(bad)).toBe('')
})

it('names the site a short link leads to, and never one the page made up', () => {
  const face = (url: string, landed: string | null, more = {}) =>
    cardFace({ ...card(url), details: { ...details, landed, ...more } }, url, false, false)!
  expect(face('https://tinyurl.com/x', 'visitbergen.com')).toMatchObject({
    site: 'visitbergen.com',
    via: 'tinyurl.com',
    layout: 'article',
    url: 'https://tinyurl.com/x',
  })
  expect(face('https://bit.ly/x', 'github.com')).toMatchObject({ site: 'GitHub', via: 'bit.ly' })
  // A provider's own short links are not a detour.
  expect(face('https://maps.app.goo.gl/x', 'google.com')).toMatchObject({
    site: 'Google Maps',
    via: null,
  })
  for (const bad of ['a.test/path', 'user@a.test', 'a b', '', 'A.test'])
    expect(face('https://bit.ly/x', bad)).toMatchObject({ site: 'bit.ly', via: null })
})

it('names the shared site on every kind of card', () => {
  const url = 'https://bit.ly/x'
  const imageUrl = 'https://publisher.example/a.jpg'
  for (const [landed, site, more] of [
    ['bsky.app', 'Bluesky', {}],
    ['maps.google.com', 'Google Maps', {}],
    ['photos.app.goo.gl', 'Google Photos', { images: 2 }],
    ['youtube.com', 'YouTube', {}],
    ['open.spotify.com', 'Spotify', {}],
    ['visitbergen.com', 'visitbergen.com', {}],
    ['visitbergen.com', 'visitbergen.com', { kind: 'direct-image' }],
    ['visitbergen.com', 'visitbergen.com', { kind: 'direct-video' }],
    ['visitbergen.com', 'visitbergen.com', { kind: 'file', format: 'PDF' }],
  ] as const) {
    const { unmount } = render(
      <LinkCards
        server="s"
        message="via"
        conversation="c"
        content={url}
        previews={[{ ...card(url), imageUrl, details: { ...details, ...more, landed } }]}
      />,
    )
    expect(document.querySelector('.chat-link-card')).toHaveTextContent(site + ' · via bit.ly')
    unmount()
  }
})

it('shows every map service on the same card, with a picture only when there is one', () => {
  const picture = 'https://maps.example/a.png'
  const face = (url: string, imageUrl: string | null, kind: string | null = null) =>
    cardFace({ ...card(url), imageUrl, details: { ...details, kind } }, url, false, false)!
  const apple = 'https://maps.apple.com/?q=Bryggen'
  const open = 'https://www.openstreetmap.org/node/1'
  expect(face(apple, picture)).toMatchObject({ site: 'Apple Maps', layout: 'map', enlarges: false })
  expect(face(apple, null)).toMatchObject({ layout: 'compact', map: true })
  expect(face(apple, picture, 'directions')).toMatchObject({ layout: 'compact', map: true })
  expect(face(open, null)).toMatchObject({ site: 'OpenStreetMap', layout: 'compact', map: true })
  for (const [url, site] of [
    ['https://maps.apple/p/abc', 'Apple Maps'],
    ['https://osm.org/go/0EEQjE--', 'OpenStreetMap'],
    ['https://openstreetmap.org.evil.test/node/1', 'openstreetmap.org.evil.test'],
    ['https://apple.com/maps', 'apple.com'],
  ])
    expect(provider(new URL(url!))).toBe(site)
})

it('keeps the lines of code, as plain text', () => {
  const url = 'https://gist.github.com/liv/6cad'
  const code = 'def tides(path):\n    return "<b>low</b>"'
  const show = (description: string, kind: string, content = url) =>
    render(
      <LinkCards
        server="s"
        message="code"
        conversation="c"
        content={content}
        previews={[
          card(example),
          {
            ...card(url),
            title: 'Tides',
            description,
            details: { ...details, kind, facts: ['tides.py'] },
          },
        ]}
      />,
    )
  const block = () => document.querySelector('.link-code')
  show(code, 'snippet')
  expect(block()?.textContent).toBe(code)
  expect(block()?.children).toHaveLength(0)
  cleanup()
  // Words about a snippet, and other pages, are ordinary text.
  show('Reads the tide table.', 'snippet')
  expect(block()).toBeNull()
  cleanup()
  show(code, 'issue')
  expect(block()).toBeNull()
  cleanup()
  // A small card has the name of the file instead.
  show(code, 'snippet', example + ' ' + url)
  expect(block()).toBeNull()
  expect(screen.getByText('tides.py')).toBeInTheDocument()
})

it('gives the day a page was written, but not the day of a film', () => {
  const time = timeFormats('24-hour')
  const label = (published: string, kind: string | null = 'article') =>
    publishedLabel({ ...details, published, kind }, time)
  expect(label('2026-06-12')).toBe('12 Jun 2026')
  expect(label('2026-06-12T12:00:00Z')).toMatch(/^1[123] Jun 2026$/)
  expect(label('2026-06-12', null)).toBe('12 Jun 2026')
  expect(label('2019-05-30', 'movie')).toBe('')
  for (const bad of ['', '2017', '2017-06', 'yesterday', '2026-13-40']) expect(label(bad)).toBe('')
})

it('shows author, date and facts on a full card', () => {
  const url = 'https://bergenfest.no/wharf'
  const show = (more: object) =>
    render(
      <LinkCards
        server="s"
        message="full"
        conversation="c"
        content={url}
        previews={[
          {
            ...card(url),
            title: 'Music',
            description: 'By the water.',
            details: { ...details, ...more },
          },
        ]}
      />,
    )
  const { unmount } = show({ kind: 'article', author: 'Liv Strand', published: '2026-06-12' })
  expect(document.querySelector('.link-source')).toHaveTextContent(
    'bergenfest.no · Liv Strand · 12 Jun 2026',
  )
  unmount()
  show({ kind: 'recipe', author: 'Mina', facts: ['40 min', 'Serves 4'] })
  expect(screen.getByText('40 min · Serves 4')).toBeInTheDocument()
  expect(screen.getByText('By the water.')).toBeInTheDocument()
})

it('shows what a linked file is without loading it', () => {
  const url = 'https://files.example.org/a'
  const show = (size: number | null) => {
    const file = { kind: 'file', facts: ['PDF document'], format: 'PDF', size }
    const view = render(
      <LinkCards
        server="s"
        message="file"
        conversation="c"
        content={url}
        previews={[
          {
            ...card(url),
            title: 'programme.pdf',
            description: null,
            imageUrl: null,
            details: { ...details, ...file },
          },
        ]}
      />,
    )
    const text = document.querySelector('.link-caption p')!.textContent!.replace(/\s+/g, ' ')
    expect(document.querySelector('.link-file')).toHaveTextContent('PDF')
    expect(document.querySelector('.link-thumbnail')).toBeNull()
    view.unmount()
    return text
  }
  expect(show(2_400_000)).toBe('PDF document · 2.4 MB')
  expect(show(146_300_000)).toBe('PDF document · 146 MB')
  expect(show(999_600)).toBe('PDF document · 1 MB')
  expect(show(4_200)).toBe('PDF document · 4 KB')
  expect(show(3_000_000_000)).toBe('PDF document · 3 GB')
  expect(show(12)).toBe('PDF document · 12 bytes')
  expect(show(null)).toBe('PDF document')
})

it('puts facts before a description on a small card only', () => {
  const time = timeFormats('24-hour')
  expect(factLine(undefined, time)).toBe('')
  const book = { ...details, kind: 'book', author: 'Liv Strand', facts: ['1937', '366 pages'] }
  expect(factLine(book, time)).toBe('Liv Strand   ·   1937   ·   366 pages')
  const soup = 'https://matprat.no/soup'
  const recipe = {
    ...card(soup),
    title: 'Fish soup',
    description: 'From the quay.',
    details: { ...details, kind: 'recipe', author: 'Mina', facts: ['40 min', 'Serves 4'] },
  }
  const show = (content: string) =>
    render(
      <LinkCards
        server="s"
        message="facts"
        conversation="c"
        content={content}
        previews={[card(example), recipe]}
      />,
    )
  show(example + ' ' + soup)
  expect(screen.getByText('40 min · Serves 4')).toBeInTheDocument()
  expect(screen.queryByText('From the quay.')).toBeNull()
  cleanup()
  show(soup)
  expect(screen.getByText('From the quay.')).toBeInTheDocument()
})

it('lets another photo stand in only when the card shows one picture', async () => {
  const photo = 'https://cdn.example.org/one.jpg'
  const post = 'https://bsky.app/profile/liv.test/post/1'
  const show = (url: string) =>
    render(
      <LinkCards
        server="s"
        message="m"
        conversation="c"
        content={url}
        previews={[{ ...card(url), imageUrl: photo, details }]}
      />,
    )
  const requests = () =>
    vi
      .mocked(invokeBridge)
      .mock.calls.filter(([command]) => command === 'attachment_transfer')
      .map(([, args]) => (args as { request: { preview: unknown } }).request.preview)
  show(example)
  await waitFor(() =>
    expect(requests()).toEqual([{ message: 'm', url: example, alone: true, size: 'medium' }]),
  )
  cleanup()
  vi.mocked(invokeBridge).mockClear()
  show(post)
  await waitFor(() =>
    expect(requests()).toEqual([
      { message: 'm', url: post, size: 'medium' },
      { message: 'm', url: post, slot: 1, size: 'small' },
    ]),
  )
})
