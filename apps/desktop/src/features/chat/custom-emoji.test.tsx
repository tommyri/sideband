import '@testing-library/jest-dom/vitest'
import {
  act,
  cleanup,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
} from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { EmojiEvent, EmojiSetView, EmojiView } from '../emoji/api'
import { resetEmojiSets, useEmojiSet, type CustomEmoji } from '../emoji/useEmojiSet'
import { RichMessage } from './RichMessage'
import { Composer } from './Composer'
import { completeOptions } from './rich-model'
import { copyWithEmojiNames } from './copy'
import { useAppStore } from '../../store/app-store'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import { invokeBridge } from '../../lib/tauri'

const events = vi.hoisted(() => ({ handler: null as null | ((event: unknown) => void) }))
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../../lib/api', () => ({ sendMessage: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (_name: string, handler: (event: { payload: unknown }) => void) => {
    events.handler = (payload) => handler({ payload })
    return () => {}
  }),
}))

const OWEN = '01ARZ3NDEKTSV4RRFFQ69G5FAV'
const ME = '01BX5ZZKBKACTAV9WEVGEMMVRZ'
const members = new Map([
  [OWEN, { id: OWEN, username: 'owen', displayName: 'Owen' }],
  [ME, { id: ME, username: 'alex', displayName: 'Alex' }],
])
const view = (name: string, extra: Partial<EmojiView> = {}): EmojiView => ({
  id: `id-${name}`,
  name,
  attachmentId: `att-${name}`,
  createdBy: OWEN,
  createdAt: 0,
  mime: 'image/png',
  size: 100,
  width: 64,
  height: 64,
  animated: false,
  src: `sideband-emoji://localhost/s/att-${name}`,
  stillSrc: `sideband-emoji://localhost/s/att-${name}/still`,
  ...extra,
})
const custom = (name: string, extra: Partial<EmojiView> = {}): CustomEmoji => {
  const emoji = view(name, extra)
  return { ...emoji, image: emoji.src }
}
const set = (...emoji: CustomEmoji[]) => new Map(emoji.map((e) => [e.name, e]))
const setView = (...emoji: EmojiView[]): EmojiSetView => ({
  supported: true,
  current: true,
  emoji,
  limits: null,
  ceilings: null,
})
const emit = (event: EmojiEvent) => act(() => events.handler?.(event))

let reduced = false
const motionListeners = new Set<() => void>()
beforeEach(() => {
  resetEmojiSets()
  events.handler = null
  reduced = false
  motionListeners.clear()
  vi.mocked(invokeBridge).mockReset().mockResolvedValue(undefined)
  window.matchMedia = vi.fn((query: string) => ({
    get matches() {
      return query === '(prefers-reduced-motion: reduce)' && reduced
    },
    addEventListener: (_: string, listener: () => void) => motionListeners.add(listener),
    removeEventListener: (_: string, listener: () => void) => motionListeners.delete(listener),
  })) as unknown as typeof window.matchMedia
})
afterEach(() => {
  cleanup()
  vi.useRealTimers()
  Reflect.deleteProperty(window, 'matchMedia')
})

const show = (content: string, emoji = set(custom('tapeloop'))) =>
  render(<RichMessage content={content} members={members} own={ME} emoji={emoji} />).container

it('renders a known custom emoji as an image named :name:, and unknown, removed and reserved names as typed', () => {
  const container = show('Rough mix is up :tapeloop: but :old_logo: and :constructor: stay')
  const image = container.querySelector('img')!
  expect(image).toHaveAttribute('src', 'sideband-emoji://localhost/s/att-tapeloop')
  expect(image).toHaveAttribute('width', '22')
  fireEvent.load(image)
  expect(screen.getByRole('img', { name: ':tapeloop:' })).toBe(image)
  expect(container.querySelectorAll('img')).toHaveLength(1)
  expect(container.textContent).toBe('Rough mix is up  but :old_logo: and :constructor: stay')
  cleanup()
  // Removed from the set: past messages show the name as typed.
  expect(show('Rough mix is up :tapeloop:', set()).textContent).toBe('Rough mix is up :tapeloop:')
})

it('renders custom emoji in headings, tables and lists but not in link text or code', () => {
  // :old_logo: is unknown or removed, :constructor: a reserved word.
  const others = ':old_logo: :constructor:'
  const container = show(
    [
      `# Mix :tapeloop: ${others}`,
      `| a | b |\n|---|---|\n| :tapeloop: | ${others} |`,
      '- item :tapeloop:',
      `[:tapeloop: ${others} link](https://example.com)`,
      `Type \`:tapeloop: ${others}\` here`,
      `\`\`\`\n:tapeloop: ${others}\n\`\`\``,
    ].join('\n\n'),
  )
  expect(container.querySelectorAll('.chat-emoji')).toHaveLength(3)
  expect(container.textContent!.match(/:old_logo: :constructor:/g)).toHaveLength(5)
  expect(container.querySelector('li .chat-emoji')).not.toBeNull()
  expect(screen.getByRole('link')).toHaveTextContent(`:tapeloop: ${others} link`)
  expect(screen.getByRole('link').querySelector('img')).toBeNull()
  expect([...container.querySelectorAll('code')].map((code) => code.textContent)).toEqual([
    `:tapeloop: ${others}`,
    `:tapeloop: ${others}\n`,
  ])
})

it('follows the standard boundary rule, matches any case and wins over a standard emoji of the same name', () => {
  const emoji = set(custom('tapeloop'), custom('tada'))
  for (const [content, count] of [
    ['a:tapeloop:b', 0],
    ['12:tapeloop:', 0],
    ['(:tapeloop:)', 1],
    [':tapeloop::tada:', 2],
    [':TapeLoop:!', 1],
  ] as const) {
    expect(show(content, emoji).querySelectorAll('.chat-emoji'), content).toHaveLength(count)
    cleanup()
  }
  const container = show('Party :tada: and :tada::smile:', emoji)
  expect(container.textContent).not.toContain('🎉')
  expect(container.textContent).toContain('😄')
  expect(container.querySelectorAll('.chat-emoji[data-emoji=":tada:"]')).toHaveLength(2)
  cleanup()
  // The name copied back is the one typed.
  expect(show(':TapeLoop:', emoji).querySelector('.chat-emoji')).toHaveAttribute(
    'data-emoji',
    ':TapeLoop:',
  )
})

it('shows :name: as text until the image loads and when it fails', () => {
  const container = show(
    'A :tapeloop: B',
    set(custom('tapeloop', { src: 'sideband-emoji://localhost/s/failing' })),
  )
  expect(container.textContent).toBe('A :tapeloop: B')
  const image = container.querySelector('img')!
  expect(image).toHaveAttribute('alt', '')
  expect(image).toHaveAttribute('loading', 'lazy')
  fireEvent.error(image)
  expect(container.querySelector('img')).toBeNull()
  expect(container.textContent).toBe('A :tapeloop: B')
  cleanup()
  // Once loaded, a row mounted again shows the image straight away.
  const first = show(':tapeloop:')
  fireEvent.load(first.querySelector('img')!)
  expect(first.textContent).toBe('')
  cleanup()
  expect(show(':tapeloop:').querySelector('img')).toHaveAttribute('alt', ':tapeloop:')
})

it('shows the name and who added it on hover, outside the message text', () => {
  vi.useFakeTimers()
  const emoji = set(
    custom('soundcheck'),
    custom('mine', { createdBy: ME }),
    custom('orphan', { createdBy: '01H00000000000000000000000' }),
  )
  const container = show('Moved :soundcheck: :mine: :orphan:', emoji)
  const [soundcheck, mine, orphan] = container.querySelectorAll('.chat-emoji')
  fireEvent.mouseEnter(soundcheck!)
  act(() => vi.advanceTimersByTime(499))
  expect(document.querySelector('.chat-emoji-tooltip')).toBeNull()
  act(() => vi.advanceTimersByTime(1))
  const tip = document.querySelector('.chat-emoji-tooltip')!
  expect(tip).toHaveTextContent(':soundcheck:Added by Owen')
  expect(tip).toHaveAttribute('aria-hidden', 'true')
  expect(container.contains(tip)).toBe(false)
  fireEvent.mouseLeave(soundcheck!)
  expect(document.querySelector('.chat-emoji-tooltip')).toBeNull()
  fireEvent.mouseEnter(mine!)
  act(() => vi.advanceTimersByTime(500))
  expect(document.querySelector('.chat-emoji-tooltip')).toHaveTextContent(':mine:Added by you')
  fireEvent.mouseLeave(mine!)
  fireEvent.mouseEnter(orphan!)
  act(() => vi.advanceTimersByTime(500))
  expect(document.querySelector('.chat-emoji-tooltip')!.textContent).toBe(':orphan:')
})

it('ranks an exact name first, then custom emoji by name, then standard emoji in catalog order', () => {
  const own = [custom('tapeloop'), custom('taco_truck'), custom('tada'), custom('mic_drop')]
  const ta = completeOptions(':', 'ta', [], own)
  expect(ta).toHaveLength(8)
  expect(ta.slice(0, 3).map((o) => [o.name, o.value, !!o.custom])).toEqual([
    ['taco_truck', ':taco_truck: ', true],
    ['tada', ':tada: ', true],
    ['tapeloop', ':tapeloop: ', true],
  ])
  // The custom :tada: replaces the standard one on this server.
  expect(ta.filter((o) => o.name === 'tada')).toHaveLength(1)
  expect(ta.slice(3).every((o) => o.glyph && !o.custom)).toBe(true)
  // An exact match comes first, custom or standard.
  expect(completeOptions(':', 'tapeloop', [], own).map((o) => o.name)).toEqual(['tapeloop'])
  const taco = completeOptions(':', 'taco', [], own)
  expect(taco.map((o) => o.name)).toEqual(['taco', 'taco_truck'])
  expect(taco[0]).toMatchObject({ glyph: '🌮', value: '🌮 ' })
  expect(completeOptions(':', 'tada', [], own).map((o) => o.name)).toEqual(['tada'])
  // Plenty of custom matches still stop at 8.
  const many = Array.from({ length: 12 }, (_, i) => custom(`ta_${String(i).padStart(2, '0')}`))
  expect(completeOptions(':', 'ta', [], many).map((o) => o.name)).toEqual(
    many.slice(0, 8).map((e) => e.name),
  )
})

it('lists custom emoji under the heading with their image and server name, and inserts :name:', async () => {
  useAppStore.setState({
    servers: [{ id: 's', label: 'Sideband HQ', localName: 'Night Shift' } as ServerSummary],
  })
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'get_emoji' ? setView(view('tapeloop')) : undefined,
  )
  render(
    <Composer
      server="s"
      channel="c"
      disabled={false}
      target={null}
      cancel={vi.fn()}
      sent={vi.fn()}
    />,
  )
  const input = screen.getByRole('textbox') as HTMLTextAreaElement
  fireEvent.change(input, { target: { value: 'Rough mix sounds :Ta', selectionStart: 20 } })
  const list = await screen.findByRole('listbox', { name: 'Emoji matching :Ta' })
  expect(screen.getByText('Emoji matching :Ta')).toHaveClass('chat-completions-heading')
  const options = screen.getAllByRole('option')
  expect(options).toHaveLength(8)
  expect(options[0]).toHaveAccessibleName(':tapeloop:, Night Shift')
  expect(options[0]).toHaveTextContent(':tapeloop:Night Shift')
  expect(options[0]!.querySelector('img')).toHaveAttribute(
    'src',
    'sideband-emoji://localhost/s/att-tapeloop',
  )
  expect(options[1]).toHaveAccessibleName(`:${options[1]!.textContent!.split(':')[1]}:`)
  expect(list).toBeInTheDocument()
  fireEvent.keyDown(input, { key: 'Enter' })
  expect(input.value).toBe('Rough mix sounds :tapeloop: ')
  await act(async () => {})
})

it('keeps each server’s set apart and applies created, deleted and replaced events', async () => {
  const sets: Record<string, EmojiSetView> = {
    a: setView(view('tapeloop')),
    b: setView(view('nightshift'), view('lgtm')),
  }
  vi.mocked(invokeBridge).mockImplementation(async (command, args) =>
    command === 'get_emoji' ? sets[(args as { serverId: string }).serverId] : undefined,
  )
  const { result, rerender } = renderHook((server: string) => useEmojiSet(server), {
    initialProps: 'a',
  })
  await waitFor(() => expect([...result.current.byName.keys()]).toEqual(['tapeloop']))
  rerender('b')
  await waitFor(() => expect([...result.current.byName.keys()]).toEqual(['nightshift', 'lgtm']))
  // An event for the other server leaves this one alone.
  emit({ serverId: 'a', change: { kind: 'created', emoji: view('mic_drop') } })
  expect([...result.current.byName.keys()]).toEqual(['nightshift', 'lgtm'])
  emit({ serverId: 'b', change: { kind: 'deleted', emoji: view('lgtm') } })
  expect([...result.current.byName.keys()]).toEqual(['nightshift'])
  emit({ serverId: 'b', change: { kind: 'created', emoji: view('green_room') } })
  expect(result.current.list.map((e) => e.name)).toEqual(['nightshift', 'green_room'])
  sets.b = setView(view('soundcheck'))
  emit({ serverId: 'b', change: { kind: 'replaced' } })
  await waitFor(() => expect([...result.current.byName.keys()]).toEqual(['soundcheck']))
  rerender('a')
  await waitFor(() => expect([...result.current.byName.keys()]).toEqual(['tapeloop']))
})

it('drops an older reply and reads again when a change arrives during a read', async () => {
  const replies: ((view: EmojiSetView) => void)[] = []
  vi.mocked(invokeBridge).mockImplementation(
    (command) =>
      new Promise((resolve) => {
        if (command === 'get_emoji') replies.push(resolve as (view: EmojiSetView) => void)
      }),
  )
  const { result } = renderHook(() => useEmojiSet('s'))
  // One read on the first reader, one more once the listener is in place.
  await waitFor(() => expect(replies).toHaveLength(2))
  expect(events.handler).not.toBeNull()
  emit({ serverId: 's', change: { kind: 'created', emoji: view('tapeloop') } })
  expect(replies).toHaveLength(3)
  await act(async () => replies[2]!(setView(view('tapeloop'))))
  await act(async () => replies[0]!(setView()))
  await act(async () => replies[1]!(setView()))
  expect([...result.current.byName.keys()]).toEqual(['tapeloop'])
})

it('uses the still image while the operating system asks for reduced motion', async () => {
  vi.mocked(invokeBridge).mockResolvedValue(setView(view('vinyl_spin', { animated: true })))
  const { result } = renderHook(() => useEmojiSet('s'))
  await waitFor(() => expect(result.current.list).toHaveLength(1))
  expect(result.current.list[0]!.image).toBe('sideband-emoji://localhost/s/att-vinyl_spin')
  reduced = true
  act(() => motionListeners.forEach((listener) => listener()))
  expect(result.current.byName.get('vinyl_spin')!.image).toBe(
    'sideband-emoji://localhost/s/att-vinyl_spin/still',
  )
})

it('survives a shell that answers nothing or fails', async () => {
  vi.mocked(invokeBridge).mockRejectedValue(new Error('The native bridge is unavailable'))
  const { result } = renderHook(() => useEmojiSet('s'))
  await act(async () => {})
  expect(result.current).toMatchObject({ supported: false, list: [] })
})

it('copies a selection with custom emoji as :name: text', () => {
  const emoji = set(custom('tapeloop'), custom('lgtm'))
  const { container } = render(
    <div onCopy={copyWithEmojiNames}>
      <RichMessage content="Mix :tapeloop: is up" members={members} own={ME} emoji={emoji} />
      <RichMessage content=":lgtm: and :old_logo:" members={members} own={ME} emoji={emoji} />
    </div>,
  )
  for (const image of container.querySelectorAll('img')) fireEvent.load(image)
  expect(container.textContent).not.toContain(':tapeloop:')
  window.getSelection()!.selectAllChildren(container)
  const data = new Map<string, string>()
  const event = new Event('copy', { bubbles: true, cancelable: true })
  Object.assign(event, {
    clipboardData: { setData: (type: string, value: string) => data.set(type, value) },
  })
  container.firstElementChild!.dispatchEvent(event)
  expect(event.defaultPrevented).toBe(true)
  expect(data.get('text/plain')).toBe('Mix :tapeloop: is up:lgtm: and :old_logo:')
  expect(data.get('text/html')).not.toContain('sideband-emoji:')
  // A selection without custom emoji copies as the webview does.
  cleanup()
  const plain = render(<div onCopy={copyWithEmojiNames}>No emoji here</div>).container
  window.getSelection()!.selectAllChildren(plain)
  const other = new Event('copy', { bubbles: true, cancelable: true })
  Object.assign(other, { clipboardData: { setData: vi.fn() } })
  plain.firstElementChild!.dispatchEvent(other)
  expect(other.defaultPrevented).toBe(false)
})

it('shows :name: as text in the reply bar', () => {
  render(
    <Composer
      server="s"
      channel="c"
      disabled={false}
      target={{
        kind: 'reply',
        message: {
          id: '01',
          authorName: 'Mina',
          content: 'Rough mix is up :tapeloop:',
          deleted: false,
        },
      }}
      cancel={vi.fn()}
      sent={vi.fn()}
    />,
  )
  expect(screen.getByText('Rough mix is up :tapeloop:')).toHaveClass('target-excerpt')
})
