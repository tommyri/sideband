import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import * as api from '../api'
import { useDisplay } from '../../display/preferences'
import { useAppStore } from '../../../store/app-store'
import { useVoiceStore } from '../../voice/store'
import { Composer } from '../../chat/Composer'
import { readRange, readText, writeRange } from '../../chat/draftFieldDom'
import { EmojiPicker } from './EmojiPicker'
import { recentEmoji } from './preferences'
import * as image from './image'
import { resetEmojiSets } from '../useEmojiSet'
import type { EmojiSetView, EmojiView } from '../api'
import { catalog } from '../../chat/rich-model'
import { COLUMNS } from './model'

vi.mock('../api', async (importOriginal) => ({
  ...(await importOriginal<typeof api>()),
  getEmoji: vi.fn(),
  addEmoji: vi.fn(),
  removeEmoji: vi.fn(),
  listenForEmoji: vi.fn(),
}))
vi.mock('../../../lib/tauri', () => ({ invokeBridge: vi.fn().mockResolvedValue(undefined) }))
vi.mock('../../../lib/api', () => ({ sendMessage: vi.fn() }))
vi.mock('./image', async (importOriginal) => ({
  ...(await importOriginal<typeof image>()),
  pick: vi.fn(),
  prepare: vi.fn(),
}))

const emoji = (name: string, createdBy = 'mina'): EmojiView => ({
  id: `id-${name}`,
  name,
  attachmentId: `a-${name}`,
  createdBy,
  createdAt: Date.UTC(2026, 11, 3),
  mime: 'image/png',
  size: 1000,
  width: 64,
  height: 64,
  animated: false,
  src: `sideband-emoji://localhost/s/a-${name}`,
  stillSrc: `sideband-emoji://localhost/s/a-${name}/still`,
})
const limits = { imageBytes: 256 * 1024, frames: 50, emoji: 1000, addsPer10Minutes: 30 }
const emojiSet = (items: EmojiView[], extra: Partial<EmojiSetView> = {}): EmojiSetView => ({
  supported: true,
  current: true,
  emoji: items,
  limits,
  ceilings: limits,
  ...extra,
})
let changed: ((event: { serverId: string }) => void) | null = null

const member = (canCreateEmoji: boolean) => {
  useVoiceStore.setState({
    views: {
      s: {
        ownUserId: 'me',
        channels: [{ id: 'c', kind: 2 }],
        members: [{ id: 'mina', displayName: 'Mina', username: 'mina' }],
        directMessages: [],
        canCreateEmoji,
      },
    } as never,
  })
}

beforeEach(() => {
  resetEmojiSets()
  localStorage.clear()
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '')
  }
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open')
  }
  URL.revokeObjectURL ??= () => {}
  vi.mocked(api.getEmoji).mockResolvedValue(
    emojiSet([emoji('tapeloop', 'me'), emoji('nightshift'), emoji('mic_drop')]),
  )
  vi.mocked(api.listenForEmoji).mockImplementation(async (listener) => {
    changed = listener as never
    return () => {}
  })
  useAppStore.setState({
    servers: [{ id: 's', label: 'Night Shift', status: { kind: 'connected' } }] as never,
  })
  member(true)
})
afterEach(() => {
  cleanup()
  useDisplay.setState({ clock: '24-hour' })
  vi.clearAllMocks()
  changed = null
})

const open = async (onChoose = vi.fn(), onClose = vi.fn()) => {
  render(<EmojiPicker server="s" onChoose={onChoose} onClose={onClose} />)
  await screen.findByRole('gridcell', { name: /^:tapeloop:/ })
  return { onChoose, onClose, search: screen.getByPlaceholderText('Search emoji') }
}
const grid = () => screen.getByRole('grid', { name: 'Emoji' })
const activeCell = () => document.getElementById(grid().getAttribute('aria-activedescendant')!)
const headings = () => screen.getAllByRole('rowheader').map((h) => h.textContent)

describe('sections and order', () => {
  it('starts with the server’s emoji, then recently used, then the catalog', async () => {
    localStorage.setItem('sideband.emoji.recent.s/me', JSON.stringify(['s:fire']))
    await open()
    expect(headings().slice(0, 3)).toEqual(['Night Shift', 'Recently used', 'Smileys and people'])
    expect(
      within(screen.getByRole('tablist'))
        .getAllByRole('tab')
        .map((t) => t.getAttribute('aria-label')),
    ).toEqual([
      'Night Shift',
      'Recently used',
      'Smileys and people',
      'Animals and nature',
      'Food and drink',
      'Travel and places',
      'Activities',
      'Objects',
      'Symbols',
      'Flags',
    ])
    expect(
      screen.getByRole('gridcell', { name: ':nightshift:, Night Shift, loading' }),
    ).toBeVisible()
  })

  it('shows standard emoji only without the custom-emoji feature', async () => {
    vi.mocked(api.getEmoji).mockResolvedValue(emojiSet([], { supported: false }))
    render(<EmojiPicker server="s" onChoose={vi.fn()} onClose={vi.fn()} />)
    await waitFor(() => expect(headings()[0]).toBe('Smileys and people'))
    expect(screen.queryByRole('tab', { name: 'Night Shift' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Add emoji' })).toBeNull()
  })

  it('marks an image that failed to load', async () => {
    await open()
    const cell = screen.getByRole('gridcell', { name: /^:mic_drop:/ })
    fireEvent.error(cell.querySelector('img')!)
    expect(cell).toHaveAccessibleName(':mic_drop:, Night Shift, image didn’t load')
    fireEvent.mouseEnter(cell)
    expect(
      screen.getByText('Image didn’t load. Choosing it still inserts :mic_drop:.'),
    ).toBeVisible()
  })
})

describe('search', () => {
  it('finds custom and standard emoji, announces the count and chooses the first on Enter', async () => {
    const { onChoose, search } = await open()
    fireEvent.change(search, { target: { value: 'mic' } })
    expect(headings()).toEqual(['Night Shift', 'Standard emoji'])
    expect(screen.getByRole('status').textContent).toMatch(/^\d+ emoji$/)
    expect(screen.getAllByRole('gridcell')[0]).toHaveAccessibleName(
      ':mic_drop:, Night Shift, loading',
    )
    fireEvent.keyDown(search, { key: 'Enter' })
    expect(onChoose).toHaveBeenCalledWith(
      expect.objectContaining({ kind: 'custom', text: ':mic_drop:', name: 'mic_drop' }),
    )
  })

  it('says when nothing matches and hides Add emoji', async () => {
    const { search } = await open()
    fireEvent.change(search, { target: { value: 'bassline' } })
    expect(screen.getByText(/^No emoji match “bassline”\./)).toBeVisible()
    expect(screen.getByRole('status')).toHaveTextContent('No emoji match bassline')
    expect(screen.queryByRole('button', { name: 'Add emoji' })).toBeNull()
  })
})

describe('keyboard', () => {
  it('moves through the grid with the arrows and chooses with Enter', async () => {
    const { onChoose, search } = await open()
    fireEvent.keyDown(search, { key: 'ArrowDown' })
    expect(grid()).toHaveFocus()
    expect(activeCell()).toHaveAccessibleName(/^:tapeloop:/)
    fireEvent.keyDown(grid(), { key: 'ArrowRight' })
    expect(activeCell()).toHaveAccessibleName(/^:nightshift:/)
    fireEvent.keyDown(grid(), { key: 'ArrowDown' })
    expect(activeCell()).toHaveAccessibleName('smiley')
    // PageUp goes to the start of the section, then to the one before.
    fireEvent.keyDown(grid(), { key: 'PageUp' })
    expect(activeCell()).toHaveAccessibleName('grinning')
    fireEvent.keyDown(grid(), { key: 'PageUp' })
    expect(activeCell()).toHaveAccessibleName(/^:tapeloop:/)
    fireEvent.keyDown(grid(), { key: 'End' })
    expect(activeCell()).toHaveAccessibleName(/^:mic_drop:/)
    fireEvent.keyDown(grid(), { key: 'Enter' })
    expect(onChoose).toHaveBeenCalledWith(expect.objectContaining({ text: ':mic_drop:' }))
  })

  it('sends a typed letter to Search', async () => {
    const { search } = await open()
    grid().focus()
    fireEvent.keyDown(grid(), { key: 't' })
    expect(search).toHaveFocus()
    expect(search).toHaveValue('t')
  })

  it('keeps its keys from the window and closes on Escape', async () => {
    const outside = vi.fn()
    window.addEventListener('keydown', outside)
    const { onClose } = await open()
    fireEvent.keyDown(grid(), { key: 'Escape' })
    expect(onClose).toHaveBeenCalledOnce()
    expect(outside).not.toHaveBeenCalled()
    window.removeEventListener('keydown', outside)
  })
})

describe('recently used', () => {
  it('records each choice for this server and shows it next time', async () => {
    const { onChoose } = await open()
    fireEvent.click(screen.getByRole('gridcell', { name: 'grinning' }))
    expect(onChoose).toHaveBeenCalledWith({
      kind: 'standard',
      text: '😀',
      name: 'grinning',
      tone: 0,
    })
    expect(recentEmoji('s', 'me')).toEqual(['s:grinning'])
    cleanup()
    await open()
    expect(headings()[1]).toBe('Recently used')
  })
})

describe('skin tones', () => {
  it('applies the default tone to every emoji with tones, and keeps it', async () => {
    const { onChoose, search } = await open()
    fireEvent.click(screen.getByRole('button', { name: 'Default skin tone' }))
    expect(screen.getByText('Applies to every emoji that has skin tones.')).toBeVisible()
    fireEvent.click(screen.getByRole('menuitemradio', { name: /Medium$/ }))
    expect(localStorage.getItem('sideband.emoji.skin-tone.s/me')).toBe('3')
    fireEvent.change(search, { target: { value: 'thumbsup' } })
    expect(screen.getAllByRole('gridcell')[0]).toHaveAccessibleName('thumbsup, medium skin tone')
    fireEvent.keyDown(search, { key: 'Enter' })
    expect(onChoose).toHaveBeenCalledWith(expect.objectContaining({ text: '👍🏽', tone: 3 }))
  })

  it('picks a tone for one use with Shift+Enter', async () => {
    const { onChoose, search } = await open()
    fireEvent.change(search, { target: { value: 'thumbsup' } })
    fireEvent.keyDown(search, { key: 'ArrowDown' })
    fireEvent.keyDown(grid(), { key: 'Enter', shiftKey: true })
    const popover = screen.getByRole('menu', { name: 'Skin tone for :thumbsup:' })
    expect(within(popover).getByRole('menuitem', { name: 'thumbsup' })).toHaveFocus()
    fireEvent.click(within(popover).getByRole('menuitem', { name: 'thumbsup, dark skin tone' }))
    expect(onChoose).toHaveBeenCalledWith(expect.objectContaining({ text: '👍🏿' }))
    expect(localStorage.getItem('sideband.emoji.skin-tone.s/me')).toBeNull()
  })

  it('closes the tone menu before the picker on Escape', async () => {
    const { onClose } = await open()
    fireEvent.click(screen.getByRole('button', { name: 'Default skin tone' }))
    fireEvent.keyDown(screen.getByRole('menu', { name: 'Default skin tone' }), { key: 'Escape' })
    expect(screen.queryByRole('menu')).toBeNull()
    expect(onClose).not.toHaveBeenCalled()
  })
})

describe('permission gating and the menu', () => {
  it('shows Add emoji only with Create emoji', async () => {
    await open()
    expect(screen.getByRole('button', { name: 'Add emoji' })).toBeVisible()
    cleanup()
    member(false)
    await open()
    expect(screen.queryByRole('button', { name: 'Add emoji' })).toBeNull()
  })

  it('offers Copy on every custom emoji and Remove only on the member’s own', async () => {
    Object.assign(navigator, { clipboard: { writeText: vi.fn().mockResolvedValue(undefined) } })
    await open()
    fireEvent.contextMenu(screen.getByRole('gridcell', { name: /^:nightshift:/ }))
    let menu = screen.getByRole('menu')
    expect(
      within(menu)
        .getAllByRole('menuitem')
        .map((i) => i.textContent),
    ).toEqual(['Copy :nightshift:'])
    fireEvent.click(within(menu).getByRole('menuitem'))
    expect(navigator.clipboard.writeText).toHaveBeenCalledWith(':nightshift:')

    fireEvent.contextMenu(screen.getByRole('gridcell', { name: /^:tapeloop:/ }))
    menu = screen.getByRole('menu')
    expect(
      within(menu)
        .getAllByRole('menuitem')
        .map((i) => i.textContent),
    ).toEqual(['Copy :tapeloop:', 'Remove :tapeloop:'])
  })

  it('hides Remove when the member loses Create emoji', async () => {
    member(false)
    await open()
    fireEvent.contextMenu(screen.getByRole('gridcell', { name: /^:tapeloop:/ }))
    expect(within(screen.getByRole('menu')).getAllByRole('menuitem')).toHaveLength(1)
  })

  it('opens with Shift+F10 and the menu key, and not on standard emoji', async () => {
    const { search } = await open()
    fireEvent.keyDown(search, { key: 'ArrowDown' })
    fireEvent.keyDown(grid(), { key: 'F10', shiftKey: true })
    expect(screen.getByRole('menuitem', { name: 'Copy :tapeloop:' })).toHaveFocus()
    fireEvent.keyDown(screen.getByRole('menu'), { key: 'Escape' })
    expect(screen.queryByRole('menu')).toBeNull()
    fireEvent.keyDown(grid(), { key: 'ContextMenu' })
    expect(screen.getByRole('menu')).toBeVisible()
    cleanup()
    await open()
    fireEvent.contextMenu(screen.getByRole('gridcell', { name: 'grinning' }))
    expect(screen.queryByRole('menu')).toBeNull()
  })

  it('confirms removal starting on Keep emoji', async () => {
    vi.mocked(api.removeEmoji).mockResolvedValue(undefined as never)
    await open()
    fireEvent.contextMenu(screen.getByRole('gridcell', { name: /^:tapeloop:/ }))
    fireEvent.click(screen.getByRole('menuitem', { name: 'Remove :tapeloop:' }))
    const dialog = screen.getByRole('dialog', { name: 'Remove :tapeloop:?' })
    expect(within(dialog).getByRole('button', { name: 'Keep emoji' })).toHaveFocus()
    // The selected format, as on the Manage emoji page, with the year once
    // it is not this year.
    const added = new Date(Date.UTC(2026, 11, 3))
    const expected = new Intl.DateTimeFormat('en-GB', {
      day: 'numeric',
      month: 'short',
      ...(added.getFullYear() === new Date().getFullYear() ? {} : { year: 'numeric' }),
    }).format(added)
    expect(dialog).toHaveTextContent(`You added it on ${expected}.`)
    fireEvent.click(within(dialog).getByRole('button', { name: 'Remove emoji' }))
    await waitFor(() => expect(api.removeEmoji).toHaveBeenCalledWith('s', 'id-tapeloop'))
    await waitFor(() => expect(screen.queryByRole('dialog', { name: /Remove/ })).toBeNull())
  })
})

describe('the emoji limit', () => {
  it('says so in the footer and in a short dialog', async () => {
    vi.mocked(api.getEmoji).mockResolvedValue(
      emojiSet([emoji('tapeloop', 'me'), emoji('nightshift'), emoji('mic_drop')], {
        limits: { ...limits, emoji: 3 },
      }),
    )
    await open()
    expect(screen.getByText('Night Shift is at its limit of 3 emoji.')).toBeVisible()
    fireEvent.click(screen.getByRole('button', { name: 'Add emoji' }))
    const dialog = screen.getByRole('dialog', { name: 'Add emoji' })
    expect(dialog).toHaveTextContent('Night Shift · 3 of 3 emoji')
    expect(dialog).toHaveTextContent(
      'Night Shift has 3 emoji, the most it allows. Ask someone with Manage emoji to make room.',
    )
    expect(within(dialog).getByRole('button', { name: 'OK' })).toHaveFocus()
    fireEvent.click(within(dialog).getByRole('button', { name: 'OK' }))
    expect(screen.getByRole('button', { name: 'Add emoji' })).toHaveFocus()
  })
})

describe('insertion at the cursor', () => {
  it('puts the choice where the caret was and closes the picker', async () => {
    vi.mocked(api.getEmoji).mockResolvedValue(emojiSet([emoji('tapeloop', 'me')]))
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
    await waitFor(() =>
      expect(screen.getByRole('textbox')).toHaveAttribute('contenteditable', 'plaintext-only'),
    )
    const input = screen.getByRole('textbox')
    input.focus()
    input.textContent = 'Soundcheck at 8'
    writeRange(input, { anchor: 10, focus: 10 })
    fireEvent.input(input)
    fireEvent.click(screen.getByRole('button', { name: 'Emoji' }))
    const cell = await screen.findByRole('gridcell', { name: /^:tapeloop:/ })
    fireEvent.click(cell)
    expect(readText(input)).toBe('Soundcheck :tapeloop: at 8')
    expect(input.querySelector('img')).toHaveAttribute('alt', ':tapeloop:')
    expect(screen.queryByRole('dialog', { name: 'Emoji picker' })).toBeNull()
    await act(() => new Promise(requestAnimationFrame))
    expect(input).toHaveFocus()
    expect(readRange(input)?.focus).toBe('Soundcheck :tapeloop:'.length)
  })

  it('keeps a file pasted or dropped on the picker out of the message', async () => {
    render(
      <Composer
        server="s"
        channel="c"
        disabled={false}
        canAttach
        target={null}
        cancel={vi.fn()}
        sent={vi.fn()}
      />,
    )
    const file = new File(['x'], 'notes.txt', { type: 'text/plain' })
    // The composer takes a pasted file as an attachment…
    expect(fireEvent.paste(screen.getByRole('textbox'), { clipboardData: { files: [file] } })).toBe(
      false,
    )
    fireEvent.click(screen.getByRole('button', { name: 'Emoji' }))
    const search = await screen.findByPlaceholderText('Search emoji')
    // …but not one pasted into the picker's Search.
    expect(fireEvent.paste(search, { clipboardData: { files: [file] } })).toBe(true)
    expect(fireEvent.drop(search, { dataTransfer: { files: [file], types: ['Files'] } })).toBe(
      false,
    )
    expect(screen.queryAllByText(/notes\.txt/)).toHaveLength(1)
  })
})

describe('Add emoji', () => {
  const still = (width = 256, height = 200, url = 'blob:tape', frames = 1): image.PickResult => ({
    ok: true,
    picked: {
      file: new File(['x'], 'tape.png', { type: 'image/png' }),
      bytes: new Uint8Array(4000),
      type: frames > 1 ? 'image/gif' : 'image/png',
      width,
      height,
      frames,
      clean: true,
      url,
      image: new Image(),
    },
  })
  const deferred = <T,>() => {
    let resolve!: (value: T) => void
    const promise = new Promise<T>((done) => {
      resolve = done
    })
    return { promise, resolve }
  }
  const selectFile = () =>
    fireEvent.change(screen.getByLabelText('Emoji image'), {
      target: { files: [new File(['x'], 'tape.png', { type: 'image/png' })] },
    })
  const readyToAdd = async (dialog: HTMLElement) => {
    vi.mocked(image.prepare).mockResolvedValue({
      bytes: new Uint8Array(3000),
      type: 'image/png',
      width: 128,
      height: 100,
    })
    await chooseFile(still())
    fireEvent.change(within(dialog).getByRole('textbox', { name: 'Name' }), {
      target: { value: 'bassline' },
    })
  }
  const addDialog = async () => {
    await open()
    fireEvent.click(screen.getByRole('button', { name: 'Add emoji' }))
    const dialog = screen.getByRole('dialog', { name: 'Add emoji' })
    expect(within(dialog).getByRole('button', { name: 'Choose image' })).toHaveFocus()
    return dialog
  }
  const chooseFile = async (result: image.PickResult) => {
    vi.mocked(image.pick).mockResolvedValue(result)
    const file = new File(['x'], 'tape.png', { type: 'image/png' })
    await act(async () => {
      fireEvent.change(screen.getByLabelText('Emoji image'), { target: { files: [file] } })
    })
  }

  it('refuses other file types under the image', async () => {
    await addDialog()
    await chooseFile({ ok: false, reason: 'type' })
    expect(
      screen.getByText('Choose a PNG, JPEG or GIF. WebP, SVG and animated PNG aren’t supported.'),
    ).toBeVisible()
  })

  it('crops square at first and checks the name as it is typed', async () => {
    const dialog = await addDialog()
    await chooseFile(still())
    expect(within(dialog).getByRole('checkbox', { name: 'Keep square' })).toBeChecked()
    expect(dialog).toHaveTextContent('Drag the square to crop.')
    const name = within(dialog).getByRole('textbox', { name: 'Name' })
    fireEvent.change(name, { target: { value: 'fire' } })
    expect(dialog).toHaveTextContent(':fire: is a standard emoji. Choose another name.')
    fireEvent.change(name, { target: { value: 'NightShift' } })
    expect(dialog).toHaveTextContent(':nightshift: is already an emoji on Night Shift.')
    expect(within(dialog).getByRole('button', { name: 'Add emoji' })).toBeDisabled()
    fireEvent.click(within(dialog).getByRole('checkbox', { name: 'Keep square' }))
    expect(dialog).toHaveTextContent('Drag any edge.')
  })

  it('puts the caret in the name when the field around it is clicked', async () => {
    const dialog = await addDialog()
    const name = within(dialog).getByRole('textbox', { name: 'Name' })
    fireEvent.change(name, { target: { value: 'bass' } })
    name.blur()
    const field = name.closest('.emoji-name-field') as HTMLElement
    expect(fireEvent.mouseDown(field)).toBe(false)
    expect(name).toHaveFocus()
    expect((name as HTMLInputElement).selectionStart).toBe(4)
    expect(fireEvent.mouseDown(name)).toBe(true)
  })

  it('shows a server refusal under its field', async () => {
    vi.mocked(image.prepare).mockResolvedValue({
      bytes: new Uint8Array(3000),
      type: 'image/png',
      width: 128,
      height: 100,
    })
    vi.mocked(api.addEmoji).mockRejectedValue({
      code: 'name_held',
      message: 'held',
      field: 'name',
      retryAfterMs: null,
    })
    const dialog = await addDialog()
    await chooseFile(still())
    const name = within(dialog).getByRole('textbox', { name: 'Name' })
    fireEvent.change(name, { target: { value: 'bassline' } })
    fireEvent.click(within(dialog).getByRole('button', { name: 'Add emoji' }))
    await waitFor(() =>
      expect(dialog).toHaveTextContent(
        ':bassline: was removed less than 30 days ago. Only members with Manage emoji can use this name.',
      ),
    )
    expect(name).toHaveFocus()
  })

  it('selects the new emoji in the picker after adding it', async () => {
    vi.mocked(image.prepare).mockResolvedValue({
      bytes: new Uint8Array(3000),
      type: 'image/png',
      width: 128,
      height: 100,
    })
    vi.mocked(api.addEmoji).mockResolvedValue(emoji('bassline', 'me'))
    const dialog = await addDialog()
    await chooseFile(still())
    fireEvent.change(within(dialog).getByRole('textbox', { name: 'Name' }), {
      target: { value: 'Bassline' },
    })
    fireEvent.click(within(dialog).getByRole('button', { name: 'Add emoji' }))
    await waitFor(() =>
      expect(api.addEmoji).toHaveBeenCalledWith('s', 'bassline', expect.any(String)),
    )
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Add emoji' })).toBeNull())
    // The set changes after the reply; the picker then selects the new emoji.
    vi.mocked(api.getEmoji).mockResolvedValue(
      emojiSet([
        emoji('tapeloop', 'me'),
        emoji('nightshift'),
        emoji('mic_drop'),
        emoji('bassline', 'me'),
      ]),
    )
    await act(async () => changed?.({ serverId: 's' }))
    await waitFor(() => expect(activeCell()).toHaveAccessibleName(/^:bassline:/))
    expect(grid()).toHaveFocus()
  })

  it('refuses a file too large to open', async () => {
    const dialog = await addDialog()
    await chooseFile({ ok: false, reason: 'dimensions', width: 20000, height: 20000 })
    expect(dialog).toHaveTextContent(
      'This image is 20,000 × 20,000 px, too large to open. Choose a smaller one.',
    )
    await chooseFile({ ok: false, reason: 'file-size', bytes: 40 * 1024 * 1024 })
    expect(dialog).toHaveTextContent('This file is 40 MiB, too large to open.')
  })

  it.each([
    ['disconnected', 'Couldn’t add :bassline:. Check the connection and try again.'],
    ['emoji_rate_limited', 'You’ve reached the limit for emoji added in the last 10 minutes.'],
    ['upload_quota', 'You’ve reached today’s upload limit on Night Shift. Try again tomorrow.'],
  ] as const)('can try again after %s', async (code, message) => {
    vi.mocked(api.addEmoji)
      .mockRejectedValueOnce({ code, message: 'x', field: null, retryAfterMs: null })
      .mockResolvedValueOnce(emoji('bassline', 'me'))
    const dialog = await addDialog()
    await readyToAdd(dialog)
    const add = within(dialog).getByRole('button', { name: 'Add emoji' })
    fireEvent.click(add)
    await waitFor(() => expect(dialog).toHaveTextContent(message))
    expect(add).toBeEnabled()
    fireEvent.click(add)
    await waitFor(() => expect(api.addEmoji).toHaveBeenCalledTimes(2))
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Add emoji' })).toBeNull())
  })

  it('reformats the original retry deadline when the member changes clocks', async () => {
    vi.mocked(api.addEmoji).mockRejectedValueOnce({
      code: 'emoji_rate_limited',
      retryAfterMs: 60_000,
    })
    const dialog = await addDialog()
    await readyToAdd(dialog)
    const now = vi.spyOn(Date, 'now').mockReturnValue(new Date(2026, 11, 15, 18, 6).getTime())
    try {
      fireEvent.click(within(dialog).getByRole('button', { name: 'Add emoji' }))
      await waitFor(() => expect(dialog).toHaveTextContent('Try again at 18:07.'))
      now.mockReturnValue(new Date(2026, 11, 15, 18, 7).getTime())
      act(() => useDisplay.setState({ clock: '12-hour' }))
      expect(dialog).toHaveTextContent('Try again at 6:07 PM.')
    } finally {
      now.mockRestore()
    }
  })

  it('stays open while the server has the upload', async () => {
    const reply = deferred<EmojiView>()
    vi.mocked(api.addEmoji).mockReturnValue(reply.promise)
    const dialog = await addDialog()
    await readyToAdd(dialog)
    fireEvent.click(within(dialog).getByRole('button', { name: 'Add emoji' }))
    await waitFor(() => expect(api.addEmoji).toHaveBeenCalledOnce())
    const cancel = within(dialog).getByRole('button', { name: 'Cancel' })
    expect(cancel).toHaveAttribute('aria-disabled', 'true')
    fireEvent.click(cancel)
    fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
    fireEvent.keyDown(dialog, { key: 'Escape' })
    expect(screen.getByRole('dialog', { name: 'Add emoji' })).toBeInTheDocument()
    await act(async () => reply.resolve(emoji('bassline', 'me')))
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Add emoji' })).toBeNull())
  })

  it('stays open, with what was typed, when the set fails to reload', async () => {
    const dialog = await addDialog()
    await readyToAdd(dialog)
    vi.mocked(api.getEmoji).mockRejectedValue({ code: 'disconnected', message: 'offline' })
    await act(async () => changed?.({ serverId: 's' }))
    await act(async () => {})
    expect(screen.getByRole('dialog', { name: 'Add emoji' })).toBe(dialog)
    expect(within(dialog).getByRole('textbox', { name: 'Name' })).toHaveValue('bassline')
    // The picker keeps the last set too.
    expect(screen.getByRole('gridcell', { name: /^:tapeloop:/ })).toBeInTheDocument()
  })

  it('keeps the image chosen last when an earlier one finishes reading later', async () => {
    const revoke = vi.spyOn(URL, 'revokeObjectURL')
    const first = deferred<image.PickResult>()
    const second = deferred<image.PickResult>()
    vi.mocked(image.pick).mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise)
    const dialog = await addDialog()
    selectFile()
    selectFile()
    await act(async () => second.resolve(still(64, 64, 'blob:second', 3)))
    await act(async () => first.resolve(still(256, 200, 'blob:first')))
    expect(dialog).toHaveTextContent('GIF · 64 × 64 · 3 frames')
    expect(revoke).toHaveBeenCalledWith('blob:first')
    expect(revoke).not.toHaveBeenCalledWith('blob:second')
  })

  it('frees an image that finishes reading after the dialog closed', async () => {
    const revoke = vi.spyOn(URL, 'revokeObjectURL')
    const reading = deferred<image.PickResult>()
    vi.mocked(image.pick).mockReturnValueOnce(reading.promise)
    const dialog = await addDialog()
    selectFile()
    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    await act(async () => reading.resolve(still(256, 200, 'blob:late')))
    expect(revoke).toHaveBeenCalledWith('blob:late')
  })
})

describe('when the set changes', () => {
  const update = async (items: EmojiView[]) => {
    vi.mocked(api.getEmoji).mockResolvedValue(emojiSet(items))
    await act(async () => changed?.({ serverId: 's' }))
    await act(async () => {})
  }

  it('keeps an open menu on its emoji when others arrive before it', async () => {
    await open()
    fireEvent.contextMenu(screen.getByRole('gridcell', { name: /^:tapeloop:/ }))
    await update([emoji('aaa', 'me'), emoji('tapeloop', 'me'), emoji('nightshift')])
    const menu = screen.getByRole('menu', { name: ':tapeloop:' })
    expect(
      within(menu)
        .getAllByRole('menuitem')
        .map((item) => item.textContent),
    ).toEqual(['Copy :tapeloop:', 'Remove :tapeloop:'])
  })

  it('closes the menu when its emoji goes, and keeps keys in the picker', async () => {
    const outside = vi.fn()
    window.addEventListener('keydown', outside)
    const { onClose } = await open()
    fireEvent.contextMenu(screen.getByRole('gridcell', { name: /^:mic_drop:/ }))
    expect(screen.getByRole('menuitem', { name: 'Copy :mic_drop:' })).toHaveFocus()
    await update([emoji('tapeloop', 'me'), emoji('nightshift')])
    expect(screen.queryByRole('menu')).toBeNull()
    expect(grid()).toHaveFocus()
    fireEvent.keyDown(document.activeElement!, { key: 'Escape' })
    expect(onClose).toHaveBeenCalledOnce()
    expect(outside).not.toHaveBeenCalled()
    window.removeEventListener('keydown', outside)
  })

  it('moves focus to Copy when Remove goes away under it', async () => {
    await open()
    fireEvent.contextMenu(screen.getByRole('gridcell', { name: /^:tapeloop:/ }))
    screen.getByRole('menuitem', { name: 'Remove :tapeloop:' }).focus()
    act(() => member(false))
    expect(screen.getByRole('menuitem', { name: 'Copy :tapeloop:' })).toHaveFocus()
  })

  it('keeps the one-time skin tone on its emoji', async () => {
    const { onChoose, search } = await open()
    fireEvent.change(search, { target: { value: 'thumbsup' } })
    fireEvent.keyDown(search, { key: 'ArrowDown' })
    fireEvent.keyDown(grid(), { key: 'Enter', shiftKey: true })
    await update([emoji('thumbsup_party'), emoji('tapeloop', 'me')])
    const popover = screen.getByRole('menu', { name: 'Skin tone for :thumbsup:' })
    fireEvent.click(within(popover).getByRole('menuitem', { name: 'thumbsup, dark skin tone' }))
    expect(onChoose).toHaveBeenCalledWith(expect.objectContaining({ text: '👍🏿' }))
  })

  it('keeps the keyboard position on its emoji, or the one in its place', async () => {
    const { search } = await open()
    fireEvent.keyDown(search, { key: 'ArrowDown' })
    fireEvent.keyDown(grid(), { key: 'ArrowRight' })
    expect(activeCell()).toHaveAccessibleName(/^:nightshift:/)
    await update([emoji('aaa'), emoji('tapeloop', 'me'), emoji('nightshift'), emoji('mic_drop')])
    expect(activeCell()).toHaveAccessibleName(/^:nightshift:/)
    await update([emoji('aaa'), emoji('tapeloop', 'me'), emoji('mic_drop')])
    expect(activeCell()).toHaveAccessibleName(/^:mic_drop:/)
  })

  it('treats an emoji someone else removed first as removed', async () => {
    vi.mocked(api.removeEmoji).mockRejectedValue({
      code: 'not_found',
      message: 'not found',
      field: null,
      retryAfterMs: null,
    })
    await open()
    fireEvent.contextMenu(screen.getByRole('gridcell', { name: /^:tapeloop:/ }))
    fireEvent.click(screen.getByRole('menuitem', { name: 'Remove :tapeloop:' }))
    fireEvent.click(screen.getByRole('button', { name: 'Remove emoji' }))
    await waitFor(() => expect(screen.queryByRole('dialog', { name: /Remove/ })).toBeNull())
    expect(grid()).toHaveFocus()
  })
})

describe('a long list', () => {
  it('keeps the keyboard position’s row in the page after scrolling away', async () => {
    const { search } = await open()
    fireEvent.keyDown(search, { key: 'ArrowDown' })
    act(() => {
      grid().scrollTop = 4000
      fireEvent.scroll(grid())
    })
    expect(activeCell()).toHaveAccessibleName(/^:tapeloop:/)
    expect(screen.queryByRole('gridcell', { name: /^:nightshift:/ })).toBeInTheDocument()
  })

  it('renders only the rows in view with the full catalog and 1,000 custom emoji', async () => {
    const many = Array.from({ length: 1000 }, (_, i) =>
      emoji(`set_${String(i + 1).padStart(4, '0')}`),
    )
    vi.mocked(api.getEmoji).mockResolvedValue(emojiSet(many))
    const started = performance.now()
    render(<EmojiPicker server="s" onChoose={vi.fn()} onClose={vi.fn()} />)
    await screen.findByRole('gridcell', { name: /^:set_0001:/ })
    const opened = performance.now() - started
    // The view is 267 px with 160 px rendered above and below it: about 15
    // rows of 40 px, plus the keyboard position's row. 20 rows is the cap.
    const cap = 20 * COLUMNS
    const items = many.length + catalog.emoji.length
    const body = grid().querySelector<HTMLElement>('.emoji-grid-body')!
    const rendered = () => {
      const cells = within(grid()).getAllByRole('gridcell')
      const images = [...grid().querySelectorAll('img')]
      expect(cells.length).toBeGreaterThan(0)
      expect(cells.length).toBeLessThanOrEqual(cap)
      expect(images.length).toBeLessThanOrEqual(cells.length)
      // Each image waits for the webview to need it.
      for (const image of images) expect(image).toHaveAttribute('loading', 'lazy')
      return { cells, images }
    }
    const scrollTo = (top: number) =>
      act(() => {
        grid().scrollTop = top
        fireEvent.scroll(grid())
      })
    expect(parseFloat(body.style.height)).toBeGreaterThan((items / COLUMNS) * 40)
    expect(rendered().images.length).toBeGreaterThan(0)
    // The middle of the server's 125 rows of emoji: its images only.
    scrollTo(2500)
    const middle = rendered()
    expect(middle.images.length).toBeGreaterThan(0)
    expect(within(grid()).getByRole('gridcell', { name: /^:set_0500:/ })).toBeInTheDocument()
    expect(within(grid()).queryByRole('gridcell', { name: /^:set_0900:/ })).toBeNull()
    // The middle of the whole grid, and its end (the flags).
    scrollTo(parseFloat(body.style.height) / 2)
    rendered()
    scrollTo(parseFloat(body.style.height) - 267)
    expect(rendered().images).toHaveLength(0)
    const last = catalog.emoji.at(-1)!.name.replace(/[_-]/g, ' ')
    expect(within(grid()).getByRole('gridcell', { name: last })).toBeInTheDocument()

    // A search that every custom emoji matches stays as small.
    const searchStarted = performance.now()
    fireEvent.change(screen.getByPlaceholderText('Search emoji'), { target: { value: 'set' } })
    const searched = performance.now() - searchStarted
    expect(rendered().images.length).toBeGreaterThan(0)
    expect(screen.getByRole('gridcell', { name: /^:set_0001:/ })).toBeInTheDocument()
    scrollTo(2000)
    rendered()
    // jsdom measures the work React and the model do, not paint. The bounds
    // are loose so a loaded machine does not fail them.
    console.info(
      `1,000 custom emoji: opened in ${Math.round(opened)} ms, searched in ${Math.round(searched)} ms`,
    )
    expect(opened).toBeLessThan(4000)
    expect(searched).toBeLessThan(4000)
  })

  it('caps what Search takes', async () => {
    const { search } = await open()
    expect(search).toHaveAttribute('maxLength', '64')
    fireEvent.change(search, { target: { value: 'q'.repeat(1000) } })
    expect((search as HTMLInputElement).value).toHaveLength(64)
    expect(within(grid()).getByText(/^No emoji match/)).toBeVisible()
  })
})
