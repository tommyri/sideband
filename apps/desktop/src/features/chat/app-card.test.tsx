import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { BridgeCardPart } from '../../lib/generated/BridgeCardPart'
import type { CardText } from '../../lib/generated/CardText'
import { invokeBridge } from '../../lib/tauri'
import { useDisplay } from '../display/preferences'
import { AppCard } from './AppCard'
import { foldText } from './card-fold'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(async () => undefined) }))

const text = (value: string, style: CardText = 'body'): BridgeCardPart => ({
  kind: 'text',
  text: value,
  style,
})
const wharf: BridgeCardPart = {
  kind: 'picture',
  index: 0,
  source: 'https://pictures.example/wharf.jpg',
  alt: 'Houses on the wharf',
  shape: 'wide',
}
const card = (message: string, parts: BridgeCardPart[]) => (
  <AppCard server="s" message={message} author="What’s on" parts={parts} />
)
const requests = () =>
  vi.mocked(invokeBridge).mock.calls.filter(([command]) => command === 'attachment_transfer')

beforeEach(() => {
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
    },
  )
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(private seen: (entries: { isIntersecting: boolean }[]) => void) {}
      observe() {
        this.seen([{ isIntersecting: true }])
      }
      unobserve() {}
      disconnect() {}
    },
  )
})
afterEach(() => {
  cleanup()
  vi.clearAllMocks()
  vi.unstubAllGlobals()
  useDisplay.setState({ linkPreviews: true })
})

it('shows text exactly as written', () => {
  const { container } = render(card('text', [text('**Bold** <b>tag</b>\nhttps://example.org')]))
  expect(screen.getByRole('group', { name: 'Card from What’s on' })).toBeInTheDocument()
  expect(container.querySelector('.card-text')?.textContent).toBe(
    '**Bold** <b>tag</b>\nhttps://example.org',
  )
  expect(container.querySelector('a, b, strong')).toBeNull()
})

it('names the site a button opens, and opens that address', async () => {
  const link = 'https://nas.home:8443/notes'
  render(
    card('button', [
      { kind: 'button', label: 'Read more', link },
      { kind: 'button', label: 'Run', link: 'javascript:alert(1)' },
    ]),
  )
  expect(screen.getAllByRole('link')).toHaveLength(1)
  const button = screen.getByRole('link', { name: 'Read more nas.home:8443' })
  expect(button).toHaveAccessibleDescription(link)
  vi.mocked(invokeBridge).mockRejectedValueOnce(new Error('No browser found'))
  fireEvent.click(button)
  expect(await screen.findByRole('alert')).toHaveTextContent('No browser found')
  expect(invokeBridge).toHaveBeenCalledWith('open_chat_link', { url: link })
})

it('asks the server for a picture by its place, and never loads its address', async () => {
  const { container } = render(card('picture', [wharf]))
  await waitFor(() => expect(requests()).toHaveLength(1))
  expect(requests()[0]?.[1]).toMatchObject({
    request: { server: 's', preview: { message: 'picture', picture: 0 } },
  })
  expect(container.innerHTML).not.toContain('pictures.example')
})

it('waits for the reader when previews are off, and remembers the choice', async () => {
  useDisplay.setState({ linkPreviews: false })
  const first = render(card('off', [wharf]))
  expect(screen.getByText('Houses on the wharf')).toBeVisible()
  expect(requests()).toHaveLength(0)
  fireEvent.click(screen.getByRole('button', { name: 'Show picture' }))
  await waitFor(() => expect(requests()).toHaveLength(1))
  // The list unmounts messages that scroll away.
  first.unmount()
  render(card('off', [wharf]))
  await waitFor(() => expect(requests()).toHaveLength(2))
  cleanup()
  // Another picture in the same place needs its own yes.
  render(card('off', [{ ...wharf, source: 'https://pictures.example/other.jpg' }]))
  expect(screen.getByRole('button', { name: 'Show picture' })).toBeInTheDocument()
  expect(requests()).toHaveLength(2)
})

it('counts paragraph lines together and other text on its own', () => {
  const root = document.createElement('div')
  const add = (place: number, style: CardText, lines: number) => {
    const element = document.createElement('div')
    element.className = 'card-text'
    element.dataset.style = style
    element.dataset.place = String(place)
    element.style.lineHeight = '20px'
    Object.defineProperty(element, 'scrollHeight', { value: lines * 20 })
    root.append(element)
    return element
  }
  const title = add(0, 'title', 3)
  const first = add(1, 'body', 4)
  const second = add(2, 'body', 3)
  const third = add(3, 'body', 1)
  document.body.append(root)
  const lines = () =>
    [title, first, second, third].map((el) =>
      el.hidden ? 0 : 'cut' in el.dataset ? Number(el.style.getPropertyValue('--lines')) : 'all',
    )
  expect(foldText(root, false)).toBe(3)
  expect(lines()).toEqual([2, 'all', 2, 0])
  expect(foldText(root, true)).toBe(3)
  expect(lines()).toEqual(['all', 'all', 'all', 'all'])
  second.remove()
  title.remove()
  expect(foldText(root, false)).toBe(-1)
  root.remove()
})

it('lists the posts in a group, three at first', () => {
  const lines = Array.from({ length: 10 }, (_, i) => `${i + 1}   Part ${i + 1}`)
  const grouped = (count: number, given: string[]) => (
    <AppCard
      server="s"
      message={`group-${count}`}
      author="Jellyfin"
      parts={[text('The Last Ferry', 'title')]}
      group={{ count, label: 'new episodes', lines: given }}
    />
  )
  const { rerender } = render(grouped(10, lines))
  const list = () => screen.getByRole('list', { name: /new episodes/ })
  const items = () => screen.getAllByRole('listitem').map((el) => el.textContent)
  expect(list()).toHaveAccessibleName('10 new episodes')
  expect(items()).toEqual(lines.slice(0, 3))
  fireEvent.click(screen.getByRole('button', { name: 'Show all 10' }))
  expect(items()).toEqual(lines)
  fireEvent.click(screen.getByRole('button', { name: 'Show less' }))
  expect(items()).toHaveLength(3)

  // The server keeps the first lines of a very large group.
  rerender(grouped(214, lines))
  expect(items()).toHaveLength(3)
  fireEvent.click(screen.getByRole('button', { name: 'Show all 214' }))
  expect(items().at(-1)).toBe('and 204 more')

  // One post is no group, so its line stands without a number.
  rerender(grouped(1, ['1   Low water']))
  expect(screen.queryByText(/new episodes/)).toBeNull()
  expect(items()).toEqual(['1   Low water'])
  expect(screen.queryByRole('button')).toBeNull()
})
