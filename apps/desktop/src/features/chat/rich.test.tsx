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
import { RichMessage } from './RichMessage'
import { Composer } from './Composer'
import {
  canonicalId,
  catalog,
  completionAt,
  completeOptions,
  emoji,
  messageLink,
  parseMessageLink,
  safeLink,
} from './rich-model'
import {
  draftKey,
  updateDraft,
  useChatDraft,
  markReplyUnavailable,
  draftNonce,
  clearDraftNonce,
} from './navigation'
import { useTyping } from './useTyping'
import { receiveChatEvent } from './api'
import { invokeBridge } from '../../lib/tauri'
import { sendMessage } from '../../lib/api'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(async () => undefined) }))
vi.mock('../../lib/api', () => ({ sendMessage: vi.fn(async () => 'sent') }))
const id = '01ARZ3NDEKTSV4RRFFQ69G5FAV'
const member = { id, username: 'immutable', displayName: 'Friendly name' }
const members = new Map([[id, member]])
beforeEach(() => {
  vi.clearAllMocks()
})
afterEach(() => {
  cleanup()
  vi.useRealTimers()
})
it('renders formatting and highlighted code but never raw HTML, images or unsafe links', () => {
  const content =
    '**bold** *italic* ~~strike~~\n\n> quote\n\n```js\nconst x = 1\n```\n\n<script>alert(1)</script><img src="https://evil.test/track" onerror="alert(1)">\n\n[x](javascript:alert%281%29) [file](file:///etc/passwd) [safe](https://example.com) ![alt](https://evil.test/image)'
  const { container } = render(<RichMessage content={content} members={members} own={id} />)
  expect(container.querySelector('strong')).toHaveTextContent('bold')
  expect(container.querySelector('em')).toHaveTextContent('italic')
  expect(container.querySelector('del')).toHaveTextContent('strike')
  expect(container.querySelector('blockquote')).toHaveTextContent('quote')
  expect(container.querySelector('.hljs-keyword')).toHaveTextContent('const')
  expect(container.querySelector('script,img,iframe')).toBeNull()
  expect(screen.getAllByRole('link')).toHaveLength(1)
  fireEvent.click(screen.getByRole('link', { name: 'safe' }))
  expect(invokeBridge).toHaveBeenCalledWith('open_chat_link', { url: 'https://example.com/' })
})
it('keeps the first number of a list and makes room for its longest number', () => {
  const { container } = render(
    <RichMessage content={'9. nine\n10. ten\n\ntext\n\n1. one'} members={members} own={id} />,
  )
  const [long, short] = container.querySelectorAll('ol')
  expect(long).toHaveAttribute('start', '9')
  expect(long?.style.getPropertyValue('--digits')).toBe('2')
  expect(short?.style.getPropertyValue('--digits')).toBe('1')
})
it('resolves canonical mention aliases, keeps code literal, and reveals nested spoiler formatting on demand', () => {
  const alias = id.toLowerCase().replaceAll('0', 'o').replaceAll('1', 'l')
  const { container } = render(
    <RichMessage
      content={`<@${alias}> @everyone :smile: \`<@${id}> :smile:\` ||secret **bold**||`}
      members={members}
      own={id}
    />,
  )
  expect(screen.getByText('@Friendly name')).toHaveAttribute('title', '@immutable')
  expect(container.querySelectorAll('mark.own')).toHaveLength(2)
  expect(container.querySelector('code')).toHaveTextContent(`\u003c@${id}> :smile:`)
  expect(screen.queryByText('secret')).not.toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Reveal spoiler' }))
  expect(screen.getByText('bold')).toBeInTheDocument()
  expect(container).toHaveTextContent('😄')
})
it('rejects overflow/invalid ids and dangerous links, retaining server scope in message links', () => {
  expect(canonicalId(id.toLowerCase())).toBe(id)
  expect(canonicalId('8'.repeat(26))).toBeNull()
  expect(canonicalId('U'.repeat(26))).toBeNull()
  for (const url of [
    'javascript:alert(1)',
    'data:text/html,hi',
    'file:///tmp/file',
    '//evil.test',
    'https://user:password@example.com',
  ])
    expect(safeLink(url)).toBe('')
  const link = messageLink('[::1]:5781', id, id)
  expect(parseMessageLink(link)).toEqual({ server: '[::1]:5781', channel: id, message: id })
  expect(parseMessageLink(link + '?redirect=https://evil.test')).toBeNull()
  expect(completionAt('Hi @fri', 7)).toEqual({ kind: '@', query: 'fri', start: 3, end: 7 })
  expect(completeOptions('@', 'immutable', [member])[0]?.value).toBe(`<@${id}> `)
})
it('renders every built-in shortcode and alias, and nothing else', () => {
  const names = catalog.emoji.flatMap((entry) => [entry.name, ...entry.aliases])
  expect(names.length).toBe(emoji.size)
  expect(new Set(catalog.emoji.map((entry) => entry.emoji)).size).toBe(catalog.emoji.length)
  const { container } = render(
    <RichMessage
      content={`${names.map((name) => `:${name}:`).join(' ')} :constructor: :hasOwnProperty:`}
      members={members}
      own={id}
    />,
  )
  expect(container.textContent).toBe(
    `${names.map((name) => emoji.get(name)).join(' ')} :constructor: :hasOwnProperty:`,
  )
  // The 31 names from before the full catalog, Slack's or kept as aliases.
  const legacy = {
    smile: '😄',
    grin: '😁',
    joy: '😂',
    slightly_smiling_face: '🙂',
    wink: '😉',
    heart: '❤️',
    heart_eyes: '😍',
    thinking: '🤔',
    eyes: '👀',
    cry: '😢',
    sob: '😭',
    angry: '😠',
    scream: '😱',
    sunglasses: '😎',
    tada: '🎉',
    party: '🥳',
    thumbsup: '👍',
    thumbsdown: '👎',
    wave: '👋',
    clap: '👏',
    pray: '🙏',
    fire: '🔥',
    rocket: '🚀',
    check: '✅',
    x: '❌',
    warning: '⚠️',
    gaming: '🎮',
    headphones: '🎧',
    coffee: '☕',
    '+1': '👍',
    '-1': '👎',
  }
  for (const [name, value] of Object.entries(legacy)) expect(emoji.get(name), name).toBe(value)
})
it('renders :name: only where it is not attached to other word characters', () => {
  const shown = (content: string) =>
    render(<RichMessage content={content} members={members} own={id} />).container.textContent
  for (const [content, expected] of [
    [':tada:', '🎉'],
    ['(:tada:)', '(🎉)'],
    ['nice :+1:!', 'nice 👍!'],
    [':tada::tada:', '🎉🎉'],
    [':tada::+1::heart:', '🎉👍❤️'],
    [':tada::nope:', '🎉:nope:'],
    ['🎉:tada:', '🎉🎉'],
    ['"x":tada:', '"x"🎉'],
    ['serde::de::Error', 'serde::de::Error'],
    ['a:b:c', 'a:b:c'],
    ['1:100:2', '1:100:2'],
    ['12:30:45', '12:30:45'],
    ['x:us:y', 'x:us:y'],
    ['é:tada:', 'é:tada:'],
    [':tada:é', ':tada:é'],
    ['::tada::', '::tada::'],
    [':tada:_x', ':tada:_x'],
    ['see https://example.com/a:tada:b', 'see https://example.com/a:tada:b'],
    ['see https://example.com/:tada:/x', 'see https://example.com/:tada:/x'],
  ] as const) {
    expect(shown(content), content).toBe(expected)
    cleanup()
  }
  const generic = shown('Foo::new::<T>()')
  expect(generic).toContain('Foo::new::')
  expect(generic).not.toContain('🆕')
  cleanup()
  const { container } = render(
    <RichMessage
      content={'Inline `:tada: x:us:y` here.\n\n```\n:tada:\n:+1:\n```'}
      members={members}
      own={id}
    />,
  )
  const code = [...container.querySelectorAll('code')].map((node) => node.textContent)
  expect(code).toEqual([':tada: x:us:y', ':tada:\n:+1:\n'])
  expect(container.textContent).not.toContain('🎉')
})
it('starts emoji suggestions where a shortcode could render', () => {
  expect(completionAt('(:ta', 4)).toEqual({ kind: ':', query: 'ta', start: 1, end: 4 })
  expect(completionAt('nice :Ta', 8)).toEqual({ kind: ':', query: 'ta', start: 5, end: 8 })
  expect(completionAt(':ta', 3)).toEqual({ kind: ':', query: 'ta', start: 0, end: 3 })
  expect(completionAt('🎉:ta', 5)).toEqual({ kind: ':', query: 'ta', start: 2, end: 5 })
  for (const draft of ['serde::d', 'a:b', '12:3', 'é:ta', ':tada::ta', 'x_:ta'])
    expect(completionAt(draft, draft.length), draft).toBeNull()
  expect(completionAt('(@fri', 5)).toBeNull()
})
it('suggests at most 8 emoji in catalog order, one row each, by any of their shortcodes', () => {
  const ta = completeOptions(':', 'ta', [])
  expect(ta).toHaveLength(8)
  expect(ta.every((option) => / :ta[a-z0-9_+-]*:$/.test(option.label))).toBe(true)
  expect(completeOptions(':', '', [])).toHaveLength(8)
  const row = (glyph: string, name: string) => ({
    label: `${glyph} :${name}:`,
    value: `${glyph} `,
    name,
    glyph,
  })
  expect(completeOptions(':', '', [])[0]).toEqual(row('😀', 'grinning'))
  expect(completeOptions(':', 'thumbsu', [])).toEqual([row('👍', 'thumbsup')])
  expect(completeOptions(':', '+1', [])).toEqual([row('👍', '+1')])
  expect(completeOptions(':', 'gaming', [])).toEqual([row('🎮', 'gaming')])
  expect(completeOptions(':', 'constructor', [])).toEqual([])
})
it('completes mentions with the keyboard without sending and supports edit-last and formatting', async () => {
  const editLast = vi.fn()
  render(
    <Composer
      server="s"
      channel="c"
      disabled={false}
      members={[member]}
      target={null}
      cancel={vi.fn()}
      sent={vi.fn()}
      editLast={editLast}
    />,
  )
  const input = screen.getByRole('textbox') as HTMLTextAreaElement
  fireEvent.keyDown(input, { key: 'ArrowUp' })
  expect(editLast).toHaveBeenCalledOnce()
  fireEvent.change(input, { target: { value: '@imm', selectionStart: 4 } })
  expect(screen.getByRole('option')).toHaveTextContent('@immutable')
  fireEvent.keyDown(input, { key: 'Enter' })
  expect(sendMessage).not.toHaveBeenCalled()
  expect(input.value).toBe(`<@${id}> `)
  fireEvent.change(input, { target: { value: 'hello' } })
  input.setSelectionRange(0, 5)
  fireEvent.keyDown(input, { key: 'b', ctrlKey: true })
  expect(input.value).toBe('**hello**')
  await act(async () => {})
})
// #264: after one letter, `:D` is more likely an emoticon than a search.
const compose = (text: string, props: Partial<Parameters<typeof Composer>[0]> = {}) => {
  render(
    <Composer
      server="s"
      channel="c"
      draftIdentity={`emoticon ${text}`}
      disabled={false}
      members={[member]}
      target={null}
      cancel={vi.fn()}
      sent={vi.fn()}
      {...props}
    />,
  )
  const input = screen.getByRole<HTMLTextAreaElement>('textbox')
  fireEvent.change(input, { target: { value: text, selectionStart: text.length } })
  return input
}
// The filled row, the key cap and what a screen reader hears always agree (#309).
const expectRow = (input: HTMLElement, selected: number | null) => {
  const options = screen.getAllByRole('option')
  options.forEach((option, index) => {
    expect(option).toHaveAttribute('aria-selected', String(index === selected))
    const cap = option.querySelector('.completion-key')
    expect(cap?.textContent).toBe(
      index === (selected ?? 0) ? (selected === null ? 'Tab' : 'Enter') : undefined,
    )
    if (cap) expect(cap).toHaveAttribute('aria-hidden', 'true')
  })
  if (selected === null) expect(input).not.toHaveAttribute('aria-activedescendant')
  else expect(input).toHaveAttribute('aria-activedescendant', options[selected]!.id)
  expect(screen.getByText('↑ ↓ to choose')).toHaveAttribute('aria-hidden', 'true')
}
const notice = () => document.querySelector('.chat-editor [aria-live="polite"]')
it('selects a row from two letters on, and none again after deleting back to one', () => {
  const input = compose('nice :D')
  expectRow(input, null)
  expect(notice()).toHaveTextContent(
    '8 emoji suggestions. Press Tab for :dotted_line_face:, or use the arrow keys to choose.',
  )
  const set = (value: string) =>
    fireEvent.change(input, { target: { value, selectionStart: value.length } })
  set('nice :Da')
  expectRow(input, 0)
  expect(notice()).toBeEmptyDOMElement()
  fireEvent.keyDown(input, { key: 'ArrowDown' })
  expectRow(input, 1)
  set('nice :D')
  expectRow(input, null)
  fireEvent.keyDown(input, { key: 'ArrowDown' })
  expect(notice()).toBeEmptyDOMElement()
  fireEvent.keyDown(input, { key: 'Escape' })
  expect(input).not.toHaveAttribute('aria-activedescendant')
  expect(notice()).toBeEmptyDOMElement()
  expect(input).toHaveValue('nice :D')
})
it('selects nothing after a colon alone', () => {
  const input = compose(':')
  expectRow(input, null)
  fireEvent.keyDown(input, { key: 'Tab' })
  expect(input).toHaveValue('😀 ')
})
it.each([':D', ':Da'])('picks the clicked row of %s, selected or not', (text) => {
  const input = compose(text)
  const row = screen.getAllByRole('option')[2]!
  const glyph = row.querySelector('.completion-emoji')!.textContent
  fireEvent.click(row)
  expect(input).toHaveValue(`${glyph} `)
  expect(sendMessage).not.toHaveBeenCalled()
})
it('keeps the first mention selected after one letter, without key caps', () => {
  const input = compose('hi @i')
  const option = screen.getByRole('option')
  expect(option).toHaveAttribute('aria-selected', 'true')
  expect(input).toHaveAttribute('aria-activedescendant', option.id)
  expect(option.querySelector('.completion-key')).toBeNull()
  expect(notice()).toBeEmptyDOMElement()
})
it.each([':D', ':P', ':o', ':x', 'nice :D', 'nice :P', 'nice :o', 'nice :x'])(
  'sends %s as typed on Enter, with the suggestions still shown',
  async (text) => {
    const input = compose(text)
    expectRow(input, null)
    fireEvent.keyDown(input, { key: 'Enter' })
    await waitFor(() => expect(input).toHaveValue(''))
    expect(sendMessage).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ content: text }))
  },
)
it.each([
  ['the first row', ['ArrowDown'], 0, 'nice 🫥 '],
  ['the second row', ['ArrowDown', 'ArrowDown'], 1, 'nice 🤤 '],
  ['the last row', ['ArrowUp'], 7, 'nice 💨 '],
  ['the first row, past the last', ['ArrowUp', 'ArrowDown'], 0, 'nice 🫥 '],
])('accepts %s after one letter once the arrow keys chose it', (_, arrows, index, expected) => {
  const input = compose('nice :D')
  for (const key of arrows) fireEvent.keyDown(input, { key })
  expectRow(input, index)
  fireEvent.keyDown(input, { key: 'Enter' })
  expect(input).toHaveValue(expected)
  expect(sendMessage).not.toHaveBeenCalled()
})
it('forgets an arrow-key choice when the text changes', async () => {
  const input = compose('nice :D')
  fireEvent.keyDown(input, { key: 'ArrowDown' })
  fireEvent.change(input, { target: { value: 'nice :P', selectionStart: 7 } })
  fireEvent.keyDown(input, { key: 'Enter' })
  await waitFor(() => expect(input).toHaveValue(''))
  expect(sendMessage).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ content: 'nice :P' }),
  )
})
it.each([
  ['Enter after two letters', 'nice :do', 'Enter', 'nice 🫥 '],
  ['Enter after :+1', 'nice :+1', 'Enter', 'nice 👍 '],
  ['Tab after one letter', 'nice :D', 'Tab', 'nice 🫥 '],
  ['Enter after a one-letter mention', 'hi @i', 'Enter', `hi <@${id}> `],
])('accepts the first suggestion with %s', (_, text, key, expected) => {
  const input = compose(text)
  fireEvent.keyDown(input, { key })
  expect(input).toHaveValue(expected)
  expect(sendMessage).not.toHaveBeenCalled()
})
it('leaves Shift+Enter, composition and Escape alone after one letter', () => {
  const input = compose('nice :D')
  fireEvent.keyDown(input, { key: 'Enter', shiftKey: true })
  fireEvent.keyDown(input, { key: 'Enter', isComposing: true })
  expect(input).toHaveValue('nice :D')
  expect(screen.getByRole('listbox')).toBeInTheDocument()
  fireEvent.keyDown(input, { key: 'Escape' })
  expect(screen.queryByRole('listbox')).toBeNull()
  expect(input).toHaveValue('nice :D')
  expect(sendMessage).not.toHaveBeenCalled()
})
it('saves an edit ending in an emoticon as typed on Enter', async () => {
  const message = { id: '01', content: 'Original' } as BridgeMessage
  const input = compose('nice :D', { target: { kind: 'edit', message } })
  fireEvent.keyDown(input, { key: 'Enter' })
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenCalledWith('chat_action', {
      serverId: 's',
      action: { kind: 'edit', message: '01', content: 'nice :D', selections: [], revision: 0 },
    }),
  )
})
it('keeps drafts separate by account, server and channel', () => {
  const key = draftKey('server', 'me', 'channel')
  const reply = { id: '01', authorName: 'Mina', content: 'Original', deleted: false }
  updateDraft(key, { text: 'unfinished', reply })
  const { result, rerender } = renderHook(
    (scope: string) => useChatDraft(scope, (draft) => draft),
    { initialProps: key },
  )
  expect(result.current).toMatchObject({ text: 'unfinished', reply })
  for (const scope of [
    draftKey('other', 'me', 'channel'),
    draftKey('server', 'other', 'channel'),
    draftKey('server', 'me', 'other'),
  ]) {
    rerender(scope)
    expect(result.current).toMatchObject({ text: '', reply: null })
  }
  rerender(key)
  act(() => markReplyUnavailable(key, 'different'))
  expect(result.current.reply).toEqual(reply)
  act(() => markReplyUnavailable(key, reply.id))
  expect(result.current).toMatchObject({
    text: 'unfinished',
    reply: { id: reply.id, deleted: true, content: '' },
  })
  act(() => updateDraft(key, { text: '', reply: null }))
  expect(result.current).toMatchObject({ text: '', reply: null })
})
it('expires typing indicators and ignores the local user or other conversations', async () => {
  vi.useFakeTimers()
  const { result } = renderHook(() => useTyping('server', 'channel', 'own'))
  const event = (user: string, channel = 'channel') =>
    receiveChatEvent({
      serverId: 'server',
      occurredAtMs: 0,
      event: { kind: 'typing', channel, user },
    })
  act(() => {
    event('own')
    event('other', 'elsewhere')
    event('alice')
  })
  expect(result.current).toEqual(['alice'])
  act(() => vi.advanceTimersByTime(6001))
  expect(result.current).toEqual([])
})
it('throttles typing and retains draft text after a failed send', async () => {
  vi.mocked(sendMessage).mockRejectedValueOnce(new Error('offline'))
  render(
    <Composer
      server="typing-test"
      channel="c"
      disabled={false}
      target={null}
      cancel={vi.fn()}
      sent={vi.fn()}
    />,
  )
  const input = screen.getByRole('textbox')
  fireEvent.change(input, { target: { value: 'hello' } })
  fireEvent.change(input, { target: { value: 'hello again' } })
  expect(
    vi.mocked(invokeBridge).mock.calls.filter(([command]) => command === 'chat_action'),
  ).toHaveLength(1)
  fireEvent.click(screen.getByRole('button', { name: 'Send' }))
  await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('offline'))
  expect(input).toHaveValue('hello again')
})

it('keeps retry nonces across composer remounts and replaces them for changed or sent drafts', () => {
  const key = draftKey('nonce-server', 'me', 'channel')
  const first = draftNonce(key, 'hello')
  expect(draftNonce(key, 'hello')).toBe(first)
  expect(draftNonce(key, 'changed')).not.toBe(first)
  const changed = draftNonce(key, 'changed')
  clearDraftNonce(key)
  expect(draftNonce(key, 'changed')).not.toBe(changed)
})
