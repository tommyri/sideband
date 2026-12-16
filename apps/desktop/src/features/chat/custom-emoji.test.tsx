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
import emojiFixtures from '../../../../../crates/ss-core/data/emoji-references.json'
import { Composer } from './Composer'
import { readRange, readText, writeRange } from './draftFieldDom'
import { completeOptions } from './rich-model'
import { copyWithEmojiNames } from './copy'
import { useAppStore } from '../../store/app-store'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import { invokeBridge } from '../../lib/tauri'
import { useVoiceStore } from '../voice/store'
import { setDefaultSkinTone } from '../emoji/picker/preferences'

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

// Model the server-supplied occurrences for display and copy fixtures.
// The shared cases below exercise the Rust eligibility decisions directly.
function FixtureMessage({
  content,
  emoji,
}: {
  content: string
  emoji: ReadonlyMap<string, CustomEmoji>
}) {
  const byId = new Map([...emoji.values()].map((e) => [e.id, e]))
  const refs = [...content.matchAll(/:([a-z0-9_+-]+):/gi)].flatMap((m) => {
    const item = emoji.get(m[1]!.toLowerCase())
    return item ? [{ start: m.index, length: m[0].length, emojiId: item.id }] : []
  })
  return <RichMessage content={content} members={members} own={ME} refs={refs} byId={byId} />
}

it.each(emojiFixtures)('renders the shared server offsets for $body', ({ body, starts }) => {
  const upload = custom('tapeloop')
  const refs = starts.map((start) => ({ start, length: 10, emojiId: upload.id }))
  const { container } = render(
    <RichMessage
      content={body}
      members={members}
      own={ME}
      refs={refs}
      byId={new Map([[upload.id, upload]])}
    />,
  )
  const displayed = [...container.querySelectorAll('.chat-emoji')].map((e) =>
    e.getAttribute('data-emoji'),
  )
  expect(displayed).toEqual(starts.map((start) => body.slice(start, start + 10)))
})

const show = (content: string, emoji = set(custom('tapeloop'))) =>
  render(<FixtureMessage content={content} emoji={emoji} />).container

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

it('keeps bound custom spellings and gives them precedence over built-in aliases', () => {
  const emoji = set(custom('tapeloop'), custom('tada'))
  for (const [content, count] of [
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

it('keeps the image’s place while it loads and shows :name: as text only when it fails', () => {
  vi.useFakeTimers()
  const failing = custom('tapeloop', { src: 'sideband-emoji://localhost/s/failing' })
  const { container, rerender } = render(
    <FixtureMessage content="A :tapeloop: B" emoji={set(failing)} />,
  )
  // Loading: the 22 px image holds its place, named :tapeloop:, no text.
  const image = container.querySelector('img')!
  expect(container.textContent).toBe('A  B')
  expect(image).toHaveAttribute('alt', ':tapeloop:')
  expect(image).toHaveAttribute('width', '22')
  expect(image).toHaveAttribute('loading', 'lazy')
  expect(container.querySelector('.chat-emoji')).toHaveAttribute('data-state', 'loading')
  fireEvent.error(image)
  expect(container.querySelector('img')).toBeNull()
  expect(container.textContent).toBe('A :tapeloop: B')
  // Tried again after 2 s, then 4 s.
  act(() => vi.advanceTimersByTime(1999))
  expect(container.querySelector('img')).toBeNull()
  act(() => vi.advanceTimersByTime(1))
  expect(container.querySelector('img')).toHaveAttribute('src', failing.src)
  expect(container.textContent).toBe('A  B')
  fireEvent.error(container.querySelector('img')!)
  act(() => vi.advanceTimersByTime(3999))
  expect(container.querySelector('img')).toBeNull()
  act(() => vi.advanceTimersByTime(1))
  fireEvent.error(container.querySelector('img')!)
  expect(container.textContent).toBe('A :tapeloop: B')
  // A change to the set tries again at once.
  rerender(<FixtureMessage content="A :tapeloop: B" emoji={set({ ...failing })} />)
  const retried = container.querySelector('img')!
  expect(retried).toHaveAttribute('src', failing.src)
  fireEvent.load(retried)
  expect(container.querySelector('.chat-emoji')).toHaveAttribute('data-state', 'loaded')
  expect(container.textContent).toBe('A  B')
  cleanup()
  // So does showing the row again.
  const again = show('A :tapeloop: B', set(custom('tapeloop', { src: 'sideband-emoji://x/other' })))
  fireEvent.error(again.querySelector('img')!)
  expect(again.querySelector('img')).toBeNull()
  cleanup()
  expect(
    show(
      'A :tapeloop: B',
      set(custom('tapeloop', { src: 'sideband-emoji://x/other' })),
    ).querySelector('img'),
  ).not.toBeNull()
  cleanup()
  // Once loaded, a row mounted again shows the image straight away.
  const first = show(':tapeloop:')
  fireEvent.load(first.querySelector('img')!)
  cleanup()
  expect(show(':tapeloop:').querySelector('.chat-emoji')).toHaveAttribute('data-state', 'loaded')
})

it('keeps the hover card inside the window at its right edge', () => {
  vi.useFakeTimers()
  const container = show('Mix :tapeloop:')
  const emoji = container.querySelector<HTMLElement>('.chat-emoji')!
  const width = 760
  Object.defineProperty(document.documentElement, 'clientWidth', {
    configurable: true,
    value: width,
  })
  emoji.getBoundingClientRect = () => ({ left: width - 10, bottom: 100 }) as DOMRect
  const measure = Element.prototype.getBoundingClientRect
  const cardWidth = vi
    .spyOn(Element.prototype, 'getBoundingClientRect')
    .mockImplementation(function (this: Element) {
      return this.classList.contains('chat-emoji-tooltip')
        ? ({ width: 120 } as DOMRect)
        : measure.call(this)
    })
  try {
    fireEvent.mouseEnter(emoji)
    act(() => vi.advanceTimersByTime(500))
    const tip = document.querySelector<HTMLElement>('.chat-emoji-tooltip')!
    expect(tip.style.left).toBe(`${width - 8 - 120}px`)
    expect(tip.style.top).toBe('108px')
    fireEvent.mouseLeave(emoji)
    // Near the left edge it stays 8 px in.
    emoji.getBoundingClientRect = () => ({ left: 10, bottom: 100 }) as DOMRect
    fireEvent.mouseEnter(emoji)
    act(() => vi.advanceTimersByTime(500))
    expect(document.querySelector<HTMLElement>('.chat-emoji-tooltip')!.style.left).toBe('8px')
  } finally {
    cardWidth.mockRestore()
    Reflect.deleteProperty(document.documentElement, 'clientWidth')
  }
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
  // The heading is drawn in capitals and hidden; the list's name keeps the case.
  const heading = screen.getByText('Emoji matching :Ta')
  expect(heading).toHaveClass('chat-completions-heading')
  expect(heading).toHaveAttribute('aria-hidden', 'true')
  expect(list.parentElement).toHaveClass('chat-completions', 'chat-emoji-completions')
  const options = screen.getAllByRole('option')
  expect(options).toHaveLength(8)
  expect(options[0]).toHaveAccessibleName(':tapeloop:, Night Shift')
  expect(options[0]).toHaveTextContent(':tapeloop:Night Shift')
  expect(options[0]!.querySelector('img')).toHaveAttribute(
    'src',
    'sideband-emoji://localhost/s/att-tapeloop',
  )
  expect(options[1]).toHaveAccessibleName(`:${options[1]!.textContent!.split(':')[1]}:`)
  // An image that fails leaves its place empty; the row still names the emoji.
  fireEvent.error(options[0]!.querySelector('img')!)
  expect(options[0]!.querySelector('img')).toBeNull()
  expect(options[0]!.querySelector('.completion-emoji')).toHaveAttribute('data-state', 'failed')
  expect(options[0]).toHaveAccessibleName(':tapeloop:, Night Shift')
  expect(options[0]).toHaveTextContent(':tapeloop:Night Shift')
  const editor = screen.getByRole('textbox', { name: 'Message' })
  fireEvent.keyDown(editor, { key: 'Enter' })
  expect(readText(editor)).toBe('Rough mix sounds :tapeloop: ')
  expect(editor.querySelector('img')).toHaveAttribute('alt', ':tapeloop:')
  // Shown again, the list tries the image again.
  editor.textContent = ':tape'
  writeRange(editor, { anchor: 5, focus: 5 })
  fireEvent.input(editor)
  expect(
    (await screen.findByRole('option', { name: ':tapeloop:, Night Shift' })).querySelector('img'),
  ).not.toBeNull()
  await act(async () => {})
})

it('shows and inserts the default skin tone in standard emoji that have tones, and only those', () => {
  const own = [custom('tapeloop'), custom('taco_truck')]
  // 👍 has tones: the row shows, inserts and says the tone.
  expect(completeOptions(':', 'thumbsu', [], [], 3)).toEqual([
    { label: '👍🏽 :thumbsup:', value: '👍🏽 ', name: 'thumbsup', glyph: '👍🏽', tone: 3 },
  ])
  // The exact match too, and two-person emoji get the tone for both.
  expect(completeOptions(':', 'wave', [], [], 5)[0]).toMatchObject({ glyph: '👋🏿', tone: 5 })
  expect(completeOptions(':', 'handshake', [], [], 2)[0]).toMatchObject({ glyph: '🤝🏼' })
  // Emoji without tones and custom emoji are as they were; so is everything
  // with no default tone. The rows, their order and count do not change.
  for (const query of ['ta', 'tada', 'wav', '', 'thumbsu', 'taco']) {
    const plain = completeOptions(':', query, [], own)
    expect(completeOptions(':', query, [], own, 0), query).toEqual(plain)
    const toned = completeOptions(':', query, [], own, 4)
    expect(toned.map((o) => o.name)).toEqual(plain.map((o) => o.name))
    toned.forEach((option, index) => {
      const before = plain[index]!
      if (option.tone === undefined) expect(option).toEqual(before)
      else expect(option.glyph).not.toBe(before.glyph)
    })
  }
  expect(completeOptions(':', 'tada', [], [], 3)).toEqual([
    { label: '🎉 :tada:', value: '🎉 ', name: 'tada', glyph: '🎉' },
  ])
})

it('follows the member’s default skin tone on this server in the composer, as it changes', async () => {
  localStorage.clear()
  useVoiceStore.setState({ views: { s: { ownUserId: ME } } as never })
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'get_emoji' ? setView() : undefined,
  )
  setDefaultSkinTone('s', ME, 3)
  // Another member's tone and this member's tone on another server do not apply.
  setDefaultSkinTone('s', OWEN, 1)
  setDefaultSkinTone('other', ME, 5)
  try {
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
    fireEvent.change(input, { target: { value: 'nice :wav', selectionStart: 9 } })
    await screen.findByRole('listbox', { name: 'Emoji matching :wav' })
    const names = () => screen.getAllByRole('option').map((o) => o.getAttribute('aria-label'))
    expect(names()).toEqual([
      ':wave:, medium skin tone',
      ':wavy_dash:',
      ':waving_black_flag:',
      ':waving_white_flag:',
    ])
    expect(screen.getAllByRole('option')[0]).toHaveTextContent('👋🏽:wave:')
    expect(screen.getAllByRole('option')[1]).toHaveTextContent('〰️:wavy_dash:')
    // A new default in the picker reaches the open list.
    act(() => setDefaultSkinTone('s', ME, 5))
    expect(names()[0]).toBe(':wave:, dark skin tone')
    expect(screen.getAllByRole('option')[0]).toHaveTextContent('👋🏿:wave:')
    act(() => setDefaultSkinTone('s', ME, 0))
    expect(names()[0]).toBe(':wave:')
    expect(screen.getAllByRole('option')[0]).toHaveTextContent('👋:wave:')
    act(() => setDefaultSkinTone('s', ME, 2))
    const editor = screen.getByRole('textbox', { name: 'Message' })
    fireEvent.keyDown(editor, { key: 'Enter' })
    expect(readText(editor)).toBe('nice 👋🏼 ')
    await act(async () => {})
  } finally {
    useVoiceStore.setState({ views: {} })
    localStorage.clear()
  }
})

it('keeps the @ list as it was, without the emoji heading', () => {
  render(
    <Composer
      server="s"
      channel="c"
      disabled={false}
      target={null}
      cancel={vi.fn()}
      sent={vi.fn()}
      members={[{ id: OWEN, username: 'owen', displayName: 'Owen' }]}
    />,
  )
  const input = screen.getByRole('textbox') as HTMLTextAreaElement
  fireEvent.change(input, { target: { value: '@ow', selectionStart: 3 } })
  const list = screen.getByRole('listbox', { name: 'Message completions' })
  expect(list).toHaveClass('chat-completions')
  expect(list).not.toHaveClass('chat-emoji-completions')
  expect(document.querySelector('.chat-completions-heading')).toBeNull()
  expect(screen.getByRole('option').className).toBe('')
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

it('swaps a message’s image for the still one when reduced motion is turned on', async () => {
  vi.mocked(invokeBridge).mockResolvedValue(setView(view('vinyl_spin', { animated: true })))
  function Message() {
    const { byName } = useEmojiSet('s')
    return <FixtureMessage content="Spin :vinyl_spin:" emoji={byName} />
  }
  const { container } = render(<Message />)
  await waitFor(() =>
    expect(container.querySelector('img')).toHaveAttribute(
      'src',
      'sideband-emoji://localhost/s/att-vinyl_spin',
    ),
  )
  fireEvent.load(container.querySelector('img')!)
  reduced = true
  act(() => motionListeners.forEach((listener) => listener()))
  const still = container.querySelector('img')!
  expect(still).toHaveAttribute('src', 'sideband-emoji://localhost/s/att-vinyl_spin/still')
  expect(still).toHaveAttribute('alt', ':vinyl_spin:')
  expect(container.querySelector('.chat-emoji')).toHaveAttribute('data-state', 'loading')
  fireEvent.load(still)
  reduced = false
  act(() => motionListeners.forEach((listener) => listener()))
  // The animated image loaded before, so it shows at once.
  expect(container.querySelector('img')).toHaveAttribute(
    'src',
    'sideband-emoji://localhost/s/att-vinyl_spin',
  )
  expect(container.querySelector('.chat-emoji')).toHaveAttribute('data-state', 'loaded')
})

it('keeps the same set when a read gives back what is already held', async () => {
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'get_emoji' ? setView(view('tapeloop'), view('lgtm')) : undefined,
  )
  const { result } = renderHook(() => useEmojiSet('s'))
  await waitFor(() => expect(result.current.list).toHaveLength(2))
  await waitFor(() => expect(invokeBridge).toHaveBeenCalledTimes(2))
  const before = result.current
  emit({ serverId: 's', change: { kind: 'replaced' } })
  await act(async () => {})
  expect(invokeBridge).toHaveBeenCalledTimes(3)
  expect(result.current).toBe(before)
  expect(result.current.byName).toBe(before.byName)
})

it('survives a shell that answers nothing or fails', async () => {
  vi.mocked(invokeBridge).mockRejectedValue(new Error('The native bridge is unavailable'))
  const { result } = renderHook(() => useEmojiSet('s'))
  await act(async () => {})
  expect(result.current).toMatchObject({ supported: false, list: [] })
})

it('reads a set again after 1 s, then 2 s, when the shell fails, while it is shown', async () => {
  vi.useFakeTimers()
  let fail = true
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command !== 'get_emoji') return undefined
    if (fail) throw new Error('offline')
    return setView(view('tapeloop'))
  })
  const reads = () => vi.mocked(invokeBridge).mock.calls.filter(([c]) => c === 'get_emoji').length
  const { result, unmount } = renderHook(() => useEmojiSet('s'))
  // The first read and the one after the listener is in place.
  await act(async () => {})
  expect(reads()).toBe(2)
  await act(async () => vi.advanceTimersByTime(999))
  expect(reads()).toBe(2)
  await act(async () => vi.advanceTimersByTime(1))
  expect(reads()).toBe(3)
  await act(async () => vi.advanceTimersByTime(1999))
  expect(reads()).toBe(3)
  fail = false
  await act(async () => vi.advanceTimersByTime(1))
  expect(reads()).toBe(4)
  expect(result.current.list.map((e) => e.name)).toEqual(['tapeloop'])
  // Not shown any more: no more tries.
  fail = true
  emit({ serverId: 's', change: { kind: 'replaced' } })
  await act(async () => {})
  unmount()
  await act(async () => vi.advanceTimersByTime(120_000))
  expect(reads()).toBe(5)
})

const copyEvent = () => {
  const data = new Map<string, string>()
  const event = new Event('copy', { bubbles: true, cancelable: true })
  Object.assign(event, {
    clipboardData: { setData: (type: string, value: string) => data.set(type, value) },
  })
  return { event, data }
}

it('copies a selection with custom emoji as :name: text', () => {
  const emoji = set(custom('tapeloop'), custom('lgtm'))
  const { container } = render(
    <div onCopy={copyWithEmojiNames}>
      <FixtureMessage content="Mix :tapeloop: is up" emoji={emoji} />
      <FixtureMessage content=":lgtm: and :old_logo:" emoji={emoji} />
    </div>,
  )
  for (const image of container.querySelectorAll('img')) fireEvent.load(image)
  expect(container.textContent).not.toContain(':tapeloop:')
  const page = container.innerHTML
  window.getSelection()!.selectAllChildren(container)
  const { event, data } = copyEvent()
  container.firstElementChild!.dispatchEvent(event)
  expect(event.defaultPrevented).toBe(true)
  expect(data.get('text/plain')).toBe('Mix :tapeloop: is up:lgtm: and :old_logo:')
  expect(data.get('text/html')).toContain(':tapeloop:')
  expect(data.get('text/html')).not.toContain('sideband-emoji:')
  // The page is as it was, selection included.
  expect(container.innerHTML).toBe(page)
  expect(window.getSelection()!.toString()).toBe('Mix  is up and :old_logo:')
  // A selection without custom emoji copies as the webview does.
  cleanup()
  const plain = render(<div onCopy={copyWithEmojiNames}>No emoji here</div>).container
  window.getSelection()!.selectAllChildren(plain)
  const other = new Event('copy', { bubbles: true, cancelable: true })
  Object.assign(other, { clipboardData: { setData: vi.fn() } })
  plain.firstElementChild!.dispatchEvent(other)
  expect(other.defaultPrevented).toBe(false)
})

it('keeps the line breaks typed in a message when copying part of it', () => {
  const { container } = render(
    <div onCopy={copyWithEmojiNames}>
      <FixtureMessage
        content={'line one\nline two :tapeloop: end'}
        emoji={set(custom('tapeloop'))}
      />
    </div>,
  )
  fireEvent.load(container.querySelector('img')!)
  // From inside the paragraph, so its element is not part of the selection.
  const paragraph = container.querySelector('p')!
  const range = document.createRange()
  range.setStart(paragraph.firstChild!, 0)
  range.setEnd(paragraph.lastChild!, paragraph.lastChild!.textContent!.length)
  window.getSelection()!.removeAllRanges()
  window.getSelection()!.addRange(range)
  const { event, data } = copyEvent()
  paragraph.dispatchEvent(event)
  expect(data.get('text/plain')).toBe('line one\nline two :tapeloop: end')
})

it('copies the name of an emoji the selection starts or ends on, and not of one beside it', () => {
  const { container } = render(
    <div onCopy={copyWithEmojiNames}>
      <FixtureMessage
        content=":tapeloop: mix :lgtm:"
        emoji={set(custom('tapeloop'), custom('lgtm'))}
      />
    </div>,
  )
  for (const image of container.querySelectorAll('img')) fireEvent.load(image)
  const [first, last] = container.querySelectorAll<HTMLElement>('.chat-emoji')
  const copy = (start: [Node, number], end: [Node, number]) => {
    const range = document.createRange()
    range.setStart(...start)
    range.setEnd(...end)
    window.getSelection()!.removeAllRanges()
    window.getSelection()!.addRange(range)
    const { event, data } = copyEvent()
    container.firstElementChild!.dispatchEvent(event)
    return data.get('text/plain') ?? null
  }
  // Selected from inside each emoji's own element.
  expect(copy([first!, 0], [last!, 1])).toBe(':tapeloop: mix :lgtm:')
  // Starting after the first image and ending before the last one.
  expect(copy([first!, 1], [last!, 0])).toBeNull()
  expect(copy([first!, 1], [last!, 1])).toBe(' mix :lgtm:')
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

it('binds repeated historical occurrences by offset and ID, never by current name', () => {
  const current = custom('tapeloop', { id: 'second' })
  const content = '🎉 :tapeloop: and **:tapeloop:** then :tapeloop:'
  const byId = new Map([[current.id, current]])
  const refs = [
    { start: 3, length: 10, emojiId: 'first' },
    { start: content.indexOf(':tapeloop:', 4), length: 10, emojiId: 'second' },
  ]
  const { container, rerender } = render(
    <RichMessage content={content} members={members} own={ME} refs={refs} byId={byId} />,
  )
  expect(container.querySelectorAll('img')).toHaveLength(1)
  expect(container.querySelector('strong img')).toHaveAttribute('alt', ':tapeloop:')
  expect(container.textContent).toBe('🎉 :tapeloop: and  then :tapeloop:')
  rerender(<RichMessage content={content} members={members} own={ME} refs={[]} byId={byId} />)
  expect(container.querySelector('img')).toBeNull()
  rerender(
    <RichMessage content={content} members={members} own={ME} refs={refs} byId={new Map()} />,
  )
  expect(container.textContent).toBe('🎉 :tapeloop: and :tapeloop: then :tapeloop:')
})

const draft = (channel: string) => (
  <Composer
    key={channel}
    server="s"
    channel={channel}
    disabled={false}
    target={null}
    cancel={vi.fn()}
    sent={vi.fn()}
    canAttach
  />
)
function pasteText(field: HTMLElement, text: string) {
  fireEvent.paste(field, {
    clipboardData: {
      files: [],
      getData: (type: string) =>
        type === 'text/plain' ? text : '<img src="https://example.invalid/">',
    },
  })
}

it('keeps focus and selection when the catalog arrives after typing', async () => {
  const pending: ((s: EmojiSetView) => void)[] = []
  vi.mocked(invokeBridge).mockImplementation((command) =>
    command === 'get_emoji'
      ? new Promise((resolve) => pending.push(resolve as (s: EmojiSetView) => void))
      : Promise.resolve(undefined),
  )
  render(draft('catalog'))
  const plain = screen.getByRole<HTMLTextAreaElement>('textbox')
  expect(plain).toHaveFocus()
  fireEvent.change(plain, { target: { value: '🎛 :tapeloop: now' } })
  plain.setSelectionRange(3, 13)
  fireEvent.select(plain)
  await waitFor(() => expect(pending.length).toBeGreaterThan(0))
  await act(async () => {
    for (const reply of pending) reply(setView(view('tapeloop')))
  })
  const field = screen.getByRole('textbox')
  expect(field).toHaveFocus()
  expect(readRange(field)).toEqual({ anchor: 3, focus: 13 })
  expect(field.querySelector('img')).toHaveAttribute('alt', ':tapeloop:')
})

it('restores the draft, responds to motion preferences and preserves a removed name', async () => {
  const tape = view('tapeloop', { animated: true })
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'get_emoji' ? setView(tape) : undefined,
  )
  const { rerender } = render(draft('motion'))
  await waitFor(() => expect(screen.getByRole('textbox')).toHaveClass('chat-draft'))
  pasteText(screen.getByRole('textbox'), '🎛 :TapeLoop: now')
  rerender(draft('other-room'))
  expect(readText(screen.getByRole('textbox'))).toBe('')
  rerender(draft('motion'))
  await act(async () => {})
  const field = screen.getByRole('textbox')
  expect(readText(field)).toBe('🎛 :TapeLoop: now')
  expect(field.querySelector('img')).toHaveAttribute('src', tape.src)
  writeRange(field, { anchor: 13, focus: 3 })
  reduced = true
  act(() => motionListeners.forEach((listener) => listener()))
  expect(field.querySelector('img')).toHaveAttribute('src', tape.stillSrc)
  expect(readRange(field)).toEqual({ anchor: 13, focus: 3 })
  emit({ serverId: 's', change: { kind: 'deleted', emoji: tape } })
  emit({ serverId: 's', change: { kind: 'created', emoji: { ...tape, id: 'another-tape' } } })
  expect(field.querySelector('img')).toBeNull()
  expect(field.textContent).toBe('🎛 :TapeLoop: now')
  expect(readRange(field)).toEqual({ anchor: 13, focus: 3 })
})

it('waits for composition, keeps files out of the text and restores the name on image failure', async () => {
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'get_emoji' ? setView(view('tapeloop')) : undefined,
  )
  render(draft('composition'))
  await waitFor(() => expect(screen.getByRole('textbox')).toHaveClass('chat-draft'))
  const field = screen.getByRole('textbox')
  fireEvent.compositionStart(field)
  field.textContent = '東京 :tapeloop:'
  writeRange(field, { anchor: 13, focus: 13 })
  fireEvent.input(field, { isComposing: true })
  fireEvent.keyDown(field, { key: 'Enter' })
  expect(field.querySelector('img')).toBeNull()
  expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled()
  fireEvent.compositionEnd(field)
  const img = field.querySelector('img')!
  expect(img).toHaveAttribute('alt', ':tapeloop:')
  fireEvent.error(img)
  expect(field.textContent).toBe('東京 :tapeloop:')
  fireEvent.paste(field, { clipboardData: { files: [new File([], 'empty.txt')] } })
  expect(await screen.findByText(/between 1 byte and 25 MiB/)).toBeInTheDocument()
  expect(readText(field)).toBe('東京 :tapeloop:')
})

it('counts raw shortcode length for the message limit and preserves intact surrogate pairs', async () => {
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'get_emoji' ? setView(view('tapeloop')) : undefined,
  )
  render(draft('length'))
  await waitFor(() => expect(screen.getByRole('textbox')).toHaveClass('chat-draft'))
  const field = screen.getByRole('textbox')
  const value = ':tapeloop: ' + 'x'.repeat(3988)
  pasteText(field, value + '🎛')
  expect(readText(field)).toBe(value)
  expect(field.querySelector('img')).toHaveAttribute('alt', ':tapeloop:')
  pasteText(field, '12')
  expect(readText(field)).toBe(value + '1')
})
