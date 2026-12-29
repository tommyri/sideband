import '@testing-library/jest-dom/vitest'
import { cleanup, render, screen } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import type { BridgePreview } from '../../lib/generated/BridgePreview'
import { LinkCards } from './LinkCards'
import { cardFace, provider } from './link-model'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(async () => []) }))
afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

type Details = NonNullable<BridgePreview['details']>
const card = (
  url: string,
  details: Partial<Details> = {},
  title = 'The Silent Fjord',
): BridgePreview => ({
  url,
  title,
  imageUrl: 'https://images.example/a.jpg',
  description: 'Who lit the last lamp?',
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
const steam = 'https://store.steampowered.com/app/620/?l=norwegian'
const gog = 'https://www.gog.com/en/game/harbour_kart'
const file = 'https://steamcommunity.com/sharedfiles/filedetails/?id=104'
const game = { kind: 'game', author: 'North Pier Games', facts: ['Windows, Linux'] }
const show = (...previews: BridgePreview[]) => {
  render(
    <LinkCards
      server="s"
      message="games"
      conversation="c"
      content={previews.map((preview) => preview.url).join(' ')}
      previews={previews}
    />,
  )
  return Array.from(document.querySelectorAll<HTMLElement>('.chat-link-card'))
}

it.each([
  [steam, 'Steam'],
  [file, 'Steam'],
  ['https://s.team/a/620', 'Steam'],
  [gog, 'GOG'],
  ['https://liv-makes.itch.io/lamp-editor', 'itch.io'],
  ['https://www.xbox.com/nb-NO/games/store/x/9N', 'Xbox'],
  ['https://store.playstation.com/en-us/concept/1', 'PlayStation'],
  ['https://www.nintendo.com/us/store/products/x/', 'Nintendo'],
  ['https://modrinth.com/mod/sodium', 'Modrinth'],
  ['https://notitch.io/x', 'notitch.io'],
  ['https://steamcommunity.com.evil.test/id/liv', 'steamcommunity.com.evil.test'],
])('names %s', (url, site) => {
  expect(provider(new URL(url))).toBe(site)
})

it('gives a single game a large card on every store', () => {
  for (const url of [steam, gog]) {
    const [first] = show(card(url, game))
    expect(first).toHaveAttribute('data-layout', 'article')
    expect(first).toHaveTextContent('North Pier Games')
    expect(first).toHaveTextContent('Windows, Linux')
    expect(first).toHaveTextContent('Who lit the last lamp?')
    // The whole link, with its language.
    expect(screen.getByRole('button', { name: 'The Silent Fjord' })).toHaveAttribute('title', url)
    cleanup()
  }
})

it('has room for several games in one message', () => {
  const kart = card(
    'https://www.nintendo.com/us/store/products/x/',
    { kind: 'game', facts: ['Nintendo Switch'] },
    'Harbour Kart',
  )
  const cards = show(card(steam, game), card(gog, game, 'Keeper of the Quay'), kart)
  expect(cards.map((c) => c.dataset.layout)).toEqual(['article', 'compact', 'compact'])
  expect(cards[1]!.querySelector('p')?.textContent).toBe('North Pier Games   ·   Windows, Linux')
  expect(cards[2]!.querySelector('p')?.textContent).toBe('Nintendo Switch')
  cleanup()
  vi.stubGlobal('matchMedia', () => ({ matches: true }))
  // The cards read the size of the window when they are first loaded.
  const small = [steam, gog].map((url) => cardFace(card(url, game), url, false, true)!.layout)
  expect(small).toEqual(['compact', 'compact'])
})

it('keeps items, players and mods small, with a square icon or portrait', () => {
  for (const [url, details, line, art] of [
    [
      file,
      { kind: 'game-item', author: 'fjordwalks', facts: ['Workshop', 'The Silent Fjord'] },
      'fjordwalks   ·   Workshop   ·   The Silent Fjord',
      'landscape',
    ],
    [
      'https://steamcommunity.com/id/julesplays',
      { kind: 'game-profile', facts: ['Profile'] },
      'Profile',
      'square',
    ],
    [
      'https://modrinth.com/mod/clear-water',
      { kind: 'game-mod', facts: ['Minecraft mod', 'Fabric, NeoForge'] },
      'Minecraft mod   ·   Fabric, NeoForge',
      'square',
    ],
  ] as const) {
    const [only] = show(card(url, { ...details, facts: [...details.facts] }, 'Wooden boats'))
    expect(only).toHaveAttribute('data-layout', 'compact')
    expect(only).toHaveAttribute('data-art', art)
    expect(only!.querySelector('p')?.textContent).toBe(line)
    cleanup()
  }
})

it('shows a screenshot as a picture, and in one line beside other links', () => {
  const shot = card(file, { kind: 'game-picture', author: 'Alex', facts: ['Screenshot'] })
  const [large] = show(shot)
  expect(large).toHaveAttribute('data-layout', 'direct')
  expect(large!.querySelector('footer')).toHaveTextContent('Steam · Screenshot · The Silent Fjord')
  cleanup()
  const [, small] = show(card(steam, game), shot)
  expect(small).toHaveAttribute('data-layout', 'compact')
  expect(small!.querySelector('p')?.textContent).toBe('Alex   ·   Screenshot')
  // Without its picture there is nothing to show large.
  expect(cardFace({ ...shot, imageUrl: null }, file, false, false)!.layout).toBe('compact')
})
