import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import * as api from '../api'
import { useAppStore } from '../../../store/app-store'
import { useVoiceStore } from '../../voice/store'
import { Composer } from '../../chat/Composer'
import { EmojiPicker } from './EmojiPicker'
import { recentEmoji } from './preferences'
import * as image from './image'
import type { EmojiSetView, EmojiView } from '../api'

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
        members: [{ id: 'mina', displayName: 'Mina', username: 'mina' }],
        canCreateEmoji,
      },
    } as never,
  })
}

beforeEach(() => {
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
  useAppStore.setState({ servers: [{ id: 's', label: 'Night Shift' }] as never })
  member(true)
})
afterEach(() => {
  cleanup()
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
    expect(dialog).toHaveTextContent('You added it on 3 Dec.')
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
    const input = screen.getByRole<HTMLTextAreaElement>('textbox')
    fireEvent.change(input, { target: { value: 'Soundcheck at 8' } })
    input.setSelectionRange(10, 10)
    fireEvent.click(screen.getByRole('button', { name: 'Emoji' }))
    const cell = await screen.findByRole('gridcell', { name: /^:tapeloop:/ })
    fireEvent.click(cell)
    expect(input).toHaveValue('Soundcheck :tapeloop: at 8')
    expect(screen.queryByRole('dialog', { name: 'Emoji picker' })).toBeNull()
    await act(() => new Promise(requestAnimationFrame))
    expect(input).toHaveFocus()
    expect(input.selectionStart).toBe('Soundcheck :tapeloop:'.length)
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
  const still = (width = 256, height = 200): image.PickResult => ({
    ok: true,
    picked: {
      file: new File(['x'], 'tape.png', { type: 'image/png' }),
      bytes: new Uint8Array(4000),
      type: 'image/png',
      width,
      height,
      frames: 1,
      url: 'blob:tape',
      image: new Image(),
    },
  })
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
    await chooseFile({ ok: false })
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
})
