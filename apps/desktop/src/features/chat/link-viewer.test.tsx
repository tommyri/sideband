import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { BridgePreview } from '../../lib/generated/BridgePreview'
import { invokeBridge } from '../../lib/tauri'
import { useDisplay } from '../display/preferences'
import { address, cardFace } from './link-model'
import { LinkCards } from './LinkCards'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))

const article = 'https://example.org/wharf'
const album = 'https://photos.app.goo.gl/abc'
const details = {
  author: null,
  handle: null,
  published: null,
  duration: null,
  count: null,
  images: 0,
  avatar: false,
  kind: null as string | null,
  quote: null,
  quoteAuthor: null,
  facts: [],
  starts: null,
  icon: false,
  landed: null,
  format: null,
  size: null,
}
const card = (url: string, more: Partial<typeof details> = {}): BridgePreview => ({
  url,
  title: 'Wharf',
  imageUrl: 'https://cdn.example.org/a.jpg',
  description: null,
  siteName: null,
  details: { ...details, ...more },
})

type Preview = { size: string; slot?: number; url: string }
const requests = () =>
  vi
    .mocked(invokeBridge)
    .mock.calls.filter(([command]) => command === 'attachment_transfer')
    .map(([, args]) => (args as { request: { preview: Preview } }).request.preview)
let refuse: (preview: Preview) => boolean

beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  let blobs = 0
  URL.createObjectURL = () => `blob:${++blobs}`
  URL.revokeObjectURL = () => {}
  refuse = () => false
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    if (command !== 'attachment_transfer') return
    if (refuse((args as { request: { preview: Preview } }).request.preview))
      throw { code: 'attachment_unavailable', message: 'Not found' }
    return JSON.stringify({ mime: 'image/jpeg', data: btoa('picture') })
  })
})
afterEach(() => {
  cleanup()
  vi.clearAllMocks()
  useDisplay.setState({ linkPreviews: true })
})

const chat = (previews: BridgePreview[]) => (
  <section className="chat">
    <LinkCards
      server="s"
      message="m"
      conversation="c"
      content={previews.map((p) => p.url).join(' ')}
      previews={previews}
    />
    <div className="chat-composer">
      <textarea aria-label="Message" aria-autocomplete="list" />
    </div>
  </section>
)
const sized = (node: Element, naturalWidth: number, naturalHeight: number) => {
  Object.defineProperties(node, {
    naturalWidth: { value: naturalWidth },
    naturalHeight: { value: naturalHeight },
  })
  fireEvent.load(node)
}
const viewer = () => screen.getByRole('dialog', { name: 'Image viewer' })

it('opens every image except those of videos and maps', () => {
  const opens = (url: string, kind: string | null = null, secondary = false) =>
    cardFace(card(url, { kind }), url, false, secondary)?.enlarges
  for (const url of [
    article,
    album,
    'https://bsky.app/profile/liv.test/post/1',
    'https://open.spotify.com/album/1',
    'https://github.com/a/b',
  ]) {
    expect(opens(url), url).toBe(true)
    expect(opens(url, null, true), url).toBe(true)
  }
  expect(opens('https://www.imdb.com/title/tt1', 'video.movie')).toBe(true)
  expect(opens('https://example.org/a.jpg', 'direct-image')).toBe(true)
  for (const url of [
    'https://youtu.be/5bGjW7d37oE',
    'https://www.youtube.com/shorts/5bGjW7d37oE',
    'https://vimeo.com/1',
    'https://twitch.tv/night',
    'https://maps.app.goo.gl/6Xv3',
  ]) {
    expect(opens(url), url).toBe(false)
    expect(opens(url, null, true), url).toBe(false)
  }
  expect(opens('https://example.org/a.mp4', 'direct-video')).toBe(false)
  expect(opens(album, 'shared-video')).toBe(false)
  expect(cardFace({ ...card(article), imageUrl: null }, article, false, false)?.enlarges).toBe(
    false,
  )
  expect(cardFace(card(article), 'https://user:secret@example.org/', false, false)).toBeNull()
})

it('shows where a link leads without its scheme', () => {
  expect(address('https://www.example.org/')).toBe('example.org')
  expect(address('https://example.org/a?b=1#c')).toBe('example.org/a?b=1#c')
  expect(address('https://example.org:8443/a')).toBe('example.org:8443/a')
  expect(address('nostr:note1abc')).toBe('nostr:note1abc')
})

it('replaces the picture on the card only with a sharper one', async () => {
  for (const [width, height, replaced] of [
    [1600, 900, true],
    // A tall picture that a dense screen already has at 1040 pixels.
    [500, 750, false],
  ] as const) {
    render(chat([card(article)]))
    const open = await screen.findByRole('button', { name: 'Enlarge image, Wharf' })
    const small = within(open).getByRole('img', { hidden: true })
    sized(small, 640, 360)
    expect(requests().map((p) => p.size)).toEqual(['medium'])
    fireEvent.click(open)
    const shown = () => within(viewer()).getByRole('img', { name: 'Wharf' })
    expect(shown()).toHaveAttribute('src', small.getAttribute('src'))
    await waitFor(() => expect(viewer().querySelector('img[hidden]')).not.toBeNull())
    const larger = viewer().querySelector('img[hidden]')!
    sized(larger, width, height)
    expect(shown().getAttribute('src') === larger.getAttribute('src')).toBe(replaced)
    expect(viewer().querySelector('img[hidden]')).toBeNull()
    expect(requests().map((p) => p.size)).toEqual(['medium', 'viewer'])
    cleanup()
    vi.clearAllMocks()
  }
})

it('keeps the place of a failed image and asks again only when told to', async () => {
  refuse = (preview) => preview.slot === 1
  render(chat([card(album, { images: 1 })]))
  fireEvent.click(await screen.findByRole('button', { name: 'Enlarge image 1 of 2, Wharf' }))
  expect(screen.queryByRole('button', { name: /2 of 2/ })).toBeNull()
  fireEvent.click(within(viewer()).getByRole('button', { name: 'Next' }))
  await within(viewer()).findByText('Image unavailable')
  expect(viewer()).toHaveTextContent('2 of 2')
  const asked = requests().length
  refuse = () => false
  fireEvent.click(within(viewer()).getByRole('button', { name: 'Try again' }))
  await within(viewer()).findByText('Loading image…')
  expect(requests()).toHaveLength(asked + 1)
  expect(viewer()).toContainElement(document.activeElement as HTMLElement)
})

it('closes when the previews or the message go away, and leaves the reader in the composer', async () => {
  const opened = async () => {
    fireEvent.click(await screen.findByRole('button', { name: 'Enlarge image, Wharf' }))
    expect(viewer()).toBeInTheDocument()
  }
  const closed = () => {
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(screen.getByRole('textbox', { name: 'Message' })).toHaveFocus()
  }
  const { rerender } = render(chat([card(article)]))
  await opened()
  act(() => useDisplay.setState({ linkPreviews: false }))
  closed()
  act(() => useDisplay.setState({ linkPreviews: true }))
  await opened()
  rerender(chat([]))
  closed()
  // It does not open again by itself when the link returns.
  rerender(chat([card(article)]))
  await screen.findByRole('button', { name: 'Enlarge image, Wharf' })
  expect(screen.queryByRole('dialog')).toBeNull()
})
