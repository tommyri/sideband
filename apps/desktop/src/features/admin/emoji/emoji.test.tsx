import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { listen } from '@tauri-apps/api/event'
import { invokeBridge } from '../../../lib/tauri'
import { useAppStore } from '../../../store/app-store'
import { useVoiceStore } from '../../voice/store'
import { AdminHost } from '../../settings/AdminHost'
import { closeAdmin } from '../../settings/useAdmin'
import { SettingsWindow } from '../../settings/SettingsWindow'
import { closeSettings, openSettings } from '../../settings/navigation'
import { adminTools } from '../../settings/adminPermissions'
import type { EmojiEvent, EmojiSetView, EmojiView } from '../../emoji/api'
import type { MemberView } from '../../../lib/generated/MemberView'
import type { ServerSummary } from '../../../lib/generated/ServerSummary'
import type { ServerView } from '../../../lib/generated/ServerView'
import { EmojiAdmin } from './EmojiAdmin'
import { timeFormats } from '../../display/time'
import { limitFields, parseLimit } from './model'
import { LOAD_TIMEOUT_MS, resetEmojiSets } from '../../emoji/useEmojiSet'

vi.mock('../../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }))

const { addedOn } = timeFormats('24-hour')
const day = Date.UTC(new Date().getFullYear(), 0, 15, 12)
const emoji = (name: string, createdBy: string, extra: Partial<EmojiView> = {}): EmojiView => ({
  id: `id-${name}`,
  name,
  attachmentId: `file-${name}`,
  createdBy,
  createdAt: day,
  mime: 'image/png',
  size: 2048,
  width: 128,
  height: 128,
  animated: false,
  src: `sideband-emoji://localhost/a/file-${name}`,
  stillSrc: `sideband-emoji://localhost/a/file-${name}/still`,
  ...extra,
})
const limits = { imageBytes: 128 * 1024, frames: 50, emoji: 1000, addsPer10Minutes: 30 }
const ceilings = { imageBytes: 512 * 1024, frames: 100, emoji: 5000, addsPer10Minutes: 100 }
const initialSet = (): EmojiSetView => ({
  supported: true,
  current: true,
  emoji: [
    emoji('tapeloop', 'mina'),
    emoji('vinyl_spin', 'owen', { mime: 'image/gif', animated: true }),
    emoji('mic_drop', 'own'),
  ],
  limits: { ...limits },
  ceilings: { ...ceilings },
})
const member = (id: string, displayName: string) =>
  ({ id, displayName, username: id }) as MemberView
const view: ServerView = {
  ownUserId: 'own',
  canModerateMembers: false,
  canManageServer: false,
  canManageRoles: true,
  canManageChannels: false,
  canManageWebhooks: false,
  canViewAuditLog: false,
  canCreateInvites: false,
  canManageInvites: false,
  canManageEmoji: true,
  channels: [],
  directMessages: [],
  moreDirectMessages: false,
  members: [member('own', 'Alex'), member('mina', 'Mina'), member('owen', 'Owen')],
  participants: [],
  activeVoice: null,
}
const summary: ServerSummary = {
  id: 'a',
  label: 'Night Shift',
  host: 'localhost',
  port: 443,
  httpsPort: 443,
  unread: 0,
  status: { kind: 'connected' },
}

let set: EmojiSetView
let listeners: ((event: { payload: EmojiEvent }) => void)[]
const emit = (event: EmojiEvent) => act(() => listeners.forEach((l) => l({ payload: event })))

beforeEach(() => {
  resetEmojiSets()
  set = initialSet()
  listeners = []
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  vi.mocked(listen).mockImplementation(async (_name, handler) => {
    const listener = handler as (typeof listeners)[number]
    listeners.push(listener)
    return () => {
      listeners = listeners.filter((l) => l !== listener)
    }
  })
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command) => {
      if (command === 'get_emoji') return structuredClone(set)
      if (command === 'remove_emoji') return undefined
      if (command === 'set_emoji_limits') return { ...limits }
    })
})
afterEach(() => {
  cleanup()
  closeSettings()
  closeAdmin()
  vi.unstubAllGlobals()
})

const mountPage = (back = vi.fn()) => {
  render(<EmojiAdmin server={summary} view={view} back={back} />)
  return back
}
// The page uses the system's number format, like the rest of the app.
const n = (value: number) => new Intl.NumberFormat().format(value)
const loaded = () => screen.findByText(`3 of ${n(1000)} emoji`)

function openAdministration(grants = view) {
  useAppStore.setState({ servers: [summary], selectedServerId: 'a' })
  useVoiceStore.setState({ views: { a: grants } })
  openSettings('display')
  render(
    <>
      <SettingsWindow />
      <AdminHost />
    </>,
  )
  const trigger = screen.getByRole('button', { name: 'Server administration' })
  trigger.focus()
  fireEvent.click(trigger)
}

describe('Server administration entry', () => {
  it('lists Emoji only with Manage emoji', () => {
    expect(adminTools(view).map((t) => t.label)).toContain('Emoji')
    expect(adminTools({ ...view, canManageEmoji: undefined }).map((t) => t.label)).not.toContain(
      'Emoji',
    )
  })

  it('opens Emoji from Settings and returns to the administration trigger', async () => {
    openAdministration()
    const row = screen.getByRole('button', { name: 'Emoji' })
    expect(row).toHaveAccessibleDescription('Remove custom emoji and change emoji limits.')
    fireEvent.click(row)
    expect(screen.getByRole('heading', { name: 'Emoji', level: 2 })).toHaveFocus()
    await loaded()
    fireEvent.click(
      within(screen.getByRole('dialog', { name: 'Emoji' })).getByRole('button', { name: 'Close' }),
    )
    expect(screen.getByRole('button', { name: 'Server administration' })).toHaveFocus()
  })

  it('hides the Emoji row without Manage emoji', () => {
    openAdministration({ ...view, canManageEmoji: false })
    expect(screen.getByRole('heading', { name: 'Roles and permissions' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Emoji' })).toBeNull()
  })
})

describe('Losing Manage emoji', () => {
  it('preserves a suspended draft until permission is lost, then destroys it', async () => {
    openAdministration()
    const select = (name: string) =>
      fireEvent.click(
        within(screen.getByRole('navigation', { name: 'Administration sections' })).getByRole(
          'button',
          { name },
        ),
      )
    select('Emoji')
    await loaded()
    fireEvent.click(screen.getByRole('button', { name: 'Limits' }))
    fireEvent.change(screen.getByLabelText('Image size'), { target: { value: '256' } })
    select('Roles and permissions')
    select('Emoji')
    expect(await screen.findByLabelText('Image size')).toHaveValue('256')
    select('Roles and permissions')
    act(() => useVoiceStore.setState({ views: { a: { ...view, canManageEmoji: false } } }))
    expect(screen.queryByLabelText('Image size')).toBeNull()
    act(() => useVoiceStore.setState({ views: { a: view } }))
    select('Emoji')
    await loaded()
    fireEvent.click(screen.getByRole('button', { name: 'Limits' }))
    expect(screen.getByLabelText('Image size')).toHaveValue('128')
    expect(invokeBridge).not.toHaveBeenCalledWith('set_emoji_limits', expect.anything())
  })
  it('closes on profile change or loss of all permissions', async () => {
    openAdministration({ ...view, canManageRoles: false })
    await loaded()
    act(() => useVoiceStore.setState({ views: { a: { ...view, ownUserId: 'owen' } } }))
    expect(screen.queryByRole('navigation', { name: 'Administration sections' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Server administration' }))
    act(() =>
      useVoiceStore.setState({
        views: { a: { ...view, ownUserId: 'owen', canManageRoles: false, canManageEmoji: false } },
      }),
    )
    expect(screen.queryByRole('navigation', { name: 'Administration sections' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Server administration' })).toBeNull()
  })
  it('keeps the section read-only while offline and reads it again on return', async () => {
    openAdministration({ ...view, canManageRoles: false })
    await loaded()
    act(() =>
      useAppStore.setState({
        servers: [{ ...summary, status: { kind: 'reconnecting', attempt: 1, delayMs: 2000 } }],
      }),
    )
    expect(screen.getByText('Connection lost · Reconnecting to Night Shift.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Remove :tapeloop:' })).toBeDisabled()
    act(() => useAppStore.setState({ servers: [summary] }))
    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'Remove :tapeloop:' })).toBeEnabled(),
    )
  })

  it('returns to the list, moves focus to its heading and does not reopen the page', async () => {
    openAdministration()
    fireEvent.click(screen.getByRole('button', { name: 'Emoji' }))
    await loaded()
    screen.getByRole('button', { name: 'Remove :tapeloop:' }).focus()
    act(() => useVoiceStore.setState({ views: { a: { ...view, canManageEmoji: undefined } } }))
    expect(screen.getByRole('heading', { name: 'Roles and permissions' })).toHaveFocus()
    expect(screen.queryByRole('button', { name: 'Emoji' })).toBeNull()
    act(() => useVoiceStore.setState({ views: { a: view } }))
    expect(screen.getByRole('button', { name: 'Emoji' })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Emoji' })).toBeNull()
  })
})

describe('Manage emoji page', () => {
  it('shows the whole set with who added each, the count and the limits', async () => {
    mountPage()
    expect(screen.getByText('Loading emoji…')).toHaveAttribute('role', 'status')
    await loaded()
    expect(
      screen.getByText(/^All custom emoji on Night Shift\. Members with Create emoji/),
    ).toBeInTheDocument()
    const limitsRow = screen.getByRole('button', { name: 'Limits' })
    expect(limitsRow).toHaveAccessibleDescription(
      `128 KiB · 50 frames · ${n(1000)} emoji · 30 adds per 10 min`,
    )
    const items = screen.getAllByRole('listitem')
    expect(items).toHaveLength(3)
    expect(items[0]).toHaveTextContent(`:tapeloop:Added by Mina · ${addedOn(day)}`)
    expect(items[1]).toHaveTextContent(`Added by Owen · ${addedOn(day)} · Animated`)
    expect(items[2]).toHaveTextContent(`Added by you · ${addedOn(day)}`)
    expect(items[0]).toHaveTextContent(`:tapeloop:, added by Mina, ${addedOn(day, true)}`)
    expect(items[0]!.querySelector('img')).toHaveAttribute('src', set.emoji[0]!.src)
    for (const e of set.emoji)
      expect(screen.getByRole('button', { name: `Remove :${e.name}:` })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Add emoji/ })).toBeNull()
    expect(screen.queryByText(/the most it allows/)).toBeNull()
  })

  it('uses the still image under reduced motion', async () => {
    vi.stubGlobal(
      'matchMedia',
      vi.fn(() => ({ matches: true, addEventListener() {}, removeEventListener() {} })),
    )
    mountPage()
    await loaded()
    const images = screen.getAllByRole('listitem').map((li) => li.querySelector('img'))
    expect(images[1]).toHaveAttribute('src', set.emoji[1]!.stillSrc)
  })

  it('follows emoji events for this server and shows the limit when it is reached', async () => {
    mountPage()
    await loaded()
    set.emoji.push(emoji('green_room', 'mina'))
    emit({ serverId: 'other', change: { kind: 'replaced' } })
    emit({ serverId: 'a', change: { kind: 'created', emoji: set.emoji[3]! } })
    await screen.findByText(`4 of ${n(1000)} emoji`)
    expect(screen.getByRole('button', { name: 'Remove :green_room:' })).toBeInTheDocument()
    set.limits = { ...limits, emoji: 4 }
    emit({ serverId: 'a', change: { kind: 'limits', limits: set.limits, ceilings } })
    await screen.findByText('4 of 4 emoji')
    expect(
      screen.getByText(
        'Night Shift has 4 emoji, the most it allows. Members can’t add more until you remove some or raise the limit.',
      ),
    ).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Limits' })).toHaveAccessibleDescription(
      '128 KiB · 50 frames · 4 emoji · 30 adds per 10 min',
    )
  })

  it('says how far over the limit the server is after the limit was lowered', async () => {
    set.limits = { ...limits, emoji: 2 }
    mountPage()
    await screen.findByText('3 of 2 emoji')
    expect(
      screen.getByText(
        'Night Shift has 3 emoji, more than its limit of 2. Members can’t add more until you remove some or raise the limit.',
      ),
    ).toBeInTheDocument()
  })

  it('writes dates in the selected format, with the year when it is not this year', () => {
    const year = new Date().getFullYear()
    const format = (at: number, options: Intl.DateTimeFormatOptions) =>
      new Intl.DateTimeFormat('en-GB', options).format(new Date(at))
    expect(addedOn(day)).toBe(format(day, { day: 'numeric', month: 'short' }))
    expect(addedOn(day, true)).toBe(format(day, { day: 'numeric', month: 'long' }))
    const lastYear = Date.UTC(year - 1, 11, 2, 12)
    expect(addedOn(lastYear)).toBe(
      format(lastYear, { day: 'numeric', month: 'short', year: 'numeric' }),
    )
  })

  it('names a bot that added an emoji like any member', async () => {
    set.emoji = [emoji('dice', 'dice-bot')]
    render(
      <EmojiAdmin
        server={summary}
        view={{ ...view, members: [...view.members, { ...member('dice-bot', 'Dice'), bot: true }] }}
        back={vi.fn()}
      />,
    )
    await screen.findByText(`1 of ${n(1000)} emoji`)
    expect(screen.getByRole('listitem')).toHaveTextContent(`Added by Dice · ${addedOn(day)}`)
  })

  it('offers Retry when the set cannot be read', async () => {
    let fail = true
    vi.mocked(invokeBridge).mockImplementation(async (command) => {
      if (command === 'get_emoji') {
        if (fail) throw { code: 'invalid_server', message: 'Unknown server.', field: null }
        return structuredClone(set)
      }
    })
    mountPage()
    expect(await screen.findByRole('alert')).toHaveTextContent('Unknown server.')
    fail = false
    fireEvent.click(screen.getByRole('button', { name: 'Retry' }))
    expect(screen.getByRole('heading', { name: 'Emoji' })).toHaveFocus()
    await loaded()
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('offers Retry when no set arrives from the server in time', async () => {
    vi.useFakeTimers()
    try {
      const unfetched = { ...set, current: false, limits: null, ceilings: null }
      vi.mocked(invokeBridge).mockImplementation(async (command) =>
        command === 'get_emoji' ? structuredClone(unfetched) : undefined,
      )
      mountPage()
      await act(() => vi.advanceTimersByTimeAsync(LOAD_TIMEOUT_MS - 1))
      expect(screen.getByText('Loading emoji…')).toBeInTheDocument()
      await act(() => vi.advanceTimersByTimeAsync(1))
      expect(screen.getByRole('alert')).toHaveTextContent('Couldn’t load emoji from Night Shift.')
      // The shell's own fetch succeeds later; its event shows the set.
      vi.mocked(invokeBridge).mockImplementation(async (command) =>
        command === 'get_emoji' ? structuredClone(set) : undefined,
      )
      emit({ serverId: 'a', change: { kind: 'replaced' } })
      await act(() => vi.advanceTimersByTimeAsync(0))
      expect(screen.getByText(`3 of ${n(1000)} emoji`)).toBeInTheDocument()
    } finally {
      vi.useRealTimers()
    }
  })

  it('says when the server has no custom emoji yet', async () => {
    set.emoji = []
    mountPage()
    await screen.findByText(`0 of ${n(1000)} emoji`)
    expect(screen.getByText('Night Shift has no custom emoji yet.')).toBeInTheDocument()
  })
})

describe('Remove', () => {
  it('starts on Keep emoji, and Escape keeps it and returns focus', async () => {
    mountPage()
    await loaded()
    const remove = screen.getByRole('button', { name: 'Remove :tapeloop:' })
    fireEvent.click(remove)
    const dialog = screen.getByRole('dialog', { name: 'Remove :tapeloop:?' })
    expect(within(dialog).getByRole('button', { name: 'Keep emoji' })).toHaveFocus()
    expect(dialog).toHaveTextContent(
      'Messages that use it will show :tapeloop: as text. Reactions with it stay and show as text too.',
    )
    expect(dialog).toHaveTextContent(
      'For 30 days only members with Manage emoji can add a new emoji named :tapeloop:.',
    )
    expect(dialog).toHaveTextContent(
      `Mina added it on ${addedOn(day)}. The image stops loading for everyone straight away.`,
    )
    fireEvent(dialog, new Event('cancel', { cancelable: true }))
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(remove).toHaveFocus()
    expect(invokeBridge).not.toHaveBeenCalledWith('remove_emoji', expect.anything())
  })

  it('removes, announces it and moves focus to the next Remove', async () => {
    mountPage()
    await loaded()
    fireEvent.click(screen.getByRole('button', { name: 'Remove :mic_drop:' }))
    expect(screen.getByRole('dialog')).toHaveTextContent(`You added it on ${addedOn(day)}.`)
    fireEvent.click(screen.getByRole('button', { name: 'Keep emoji' }))
    fireEvent.click(screen.getByRole('button', { name: 'Remove :vinyl_spin:' }))
    fireEvent.click(screen.getByRole('button', { name: 'Remove emoji' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(invokeBridge).toHaveBeenCalledWith('remove_emoji', {
      serverId: 'a',
      emojiId: 'id-vinyl_spin',
    })
    expect(screen.getByText(':vinyl_spin: removed')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Remove :vinyl_spin:' })).toBeNull()
    expect(screen.getByRole('button', { name: 'Remove :mic_drop:' })).toHaveFocus()
    // The event that follows changes nothing on screen.
    const [gone] = set.emoji.splice(1, 1)
    emit({ serverId: 'a', change: { kind: 'deleted', emoji: gone! } })
    await screen.findByText(`2 of ${n(1000)} emoji`)
  })

  it('moves focus to the previous Remove, then to Limits, when the last is removed', async () => {
    set.emoji = set.emoji.slice(0, 2)
    mountPage()
    await screen.findByText(`2 of ${n(1000)} emoji`)
    fireEvent.click(screen.getByRole('button', { name: 'Remove :vinyl_spin:' }))
    fireEvent.click(screen.getByRole('button', { name: 'Remove emoji' }))
    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'Remove :tapeloop:' })).toHaveFocus(),
    )
    fireEvent.click(screen.getByRole('button', { name: 'Remove :tapeloop:' }))
    fireEvent.click(screen.getByRole('button', { name: 'Remove emoji' }))
    await waitFor(() => expect(screen.getByRole('button', { name: 'Limits' })).toHaveFocus())
    expect(screen.getByText('Night Shift has no custom emoji yet.')).toBeInTheDocument()
  })

  it('keeps the dialog open with the error when the removal fails', async () => {
    vi.mocked(invokeBridge).mockImplementation(async (command) => {
      if (command === 'get_emoji') return structuredClone(set)
      if (command === 'remove_emoji')
        throw {
          code: 'forbidden',
          message: 'You need Manage emoji to remove this emoji.',
          field: null,
          retryAfterMs: null,
        }
    })
    mountPage()
    await loaded()
    fireEvent.click(screen.getByRole('button', { name: 'Remove :tapeloop:' }))
    fireEvent.click(screen.getByRole('button', { name: 'Remove emoji' }))
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'You need Manage emoji to remove this emoji.',
    )
    expect(screen.getByRole('dialog')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Remove :tapeloop:' })).toBeInTheDocument()
  })

  it('treats an emoji someone else already removed as removed', async () => {
    vi.mocked(invokeBridge).mockImplementation(async (command) => {
      if (command === 'get_emoji') return structuredClone(set)
      if (command === 'remove_emoji')
        throw { code: 'not_found', message: 'Unknown emoji.', field: null, retryAfterMs: null }
    })
    mountPage()
    await loaded()
    fireEvent.click(screen.getByRole('button', { name: 'Remove :tapeloop:' }))
    fireEvent.click(screen.getByRole('button', { name: 'Remove emoji' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(screen.queryByRole('alert')).toBeNull()
    expect(screen.queryByRole('button', { name: 'Remove :tapeloop:' })).toBeNull()
  })
})

describe('Emoji limits', () => {
  const openLimits = async () => {
    mountPage()
    await loaded()
    fireEvent.click(screen.getByRole('button', { name: 'Limits' }))
    expect(screen.getByRole('heading', { name: 'Emoji limits' })).toHaveFocus()
  }

  it('shows each limit with its unit and the operator’s range', async () => {
    await openLimits()
    expect(
      screen.getByText(
        'Apply to new emoji. Lowering a limit keeps the emoji Night Shift already has. The server operator sets each maximum.',
      ),
    ).toBeInTheDocument()
    const fields = [
      ['Image size', '128', 'KiB 1 to 512 KiB'],
      ['Animation frames', '50', 'frames 1 to 100'],
      ['Emoji on Night Shift', n(1000), `emoji 1 to ${n(5000)}`],
      ['Adds per member', '30', 'per 10 min 1 to 100'],
    ]
    for (const [label, value, description] of fields) {
      const input = screen.getByLabelText(label!)
      expect(input).toHaveValue(value)
      expect(input).toHaveAccessibleDescription(description!)
    }
    expect(
      screen.getByText('Changes apply to the next upload and are recorded in the audit log.'),
    ).toBeInTheDocument()
  })

  it('refuses a value above the maximum and focuses it on Save', async () => {
    await openLimits()
    const size = screen.getByLabelText('Image size')
    fireEvent.change(size, { target: { value: '600' } })
    fireEvent.blur(size)
    expect(size).toHaveAttribute('aria-invalid', 'true')
    expect(size).toHaveAccessibleDescription('KiB Enter a number from 1 to 512.')
    const frames = screen.getByLabelText('Animation frames')
    fireEvent.change(frames, { target: { value: '0' } })
    frames.focus()
    fireEvent.click(screen.getByRole('button', { name: 'Save limits' }))
    expect(size).toHaveFocus()
    expect(frames).toHaveAccessibleDescription('frames Enter a number from 1 to 100.')
    fireEvent.change(screen.getByLabelText('Emoji on Night Shift'), {
      target: { value: 'many' },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Save limits' }))
    expect(screen.getByLabelText('Emoji on Night Shift')).toHaveAccessibleDescription(
      `emoji Enter a number from 1 to ${n(5000)}.`,
    )
    expect(invokeBridge).not.toHaveBeenCalledWith('set_emoji_limits', expect.anything())
  })

  it('saves only the limits that changed, in bytes for the image size', async () => {
    await openLimits()
    fireEvent.change(screen.getByLabelText('Image size'), { target: { value: '256' } })
    fireEvent.change(screen.getByLabelText('Emoji on Night Shift'), {
      target: { value: n(2000) },
    })
    // Edited back to the limit in force: not sent.
    fireEvent.change(screen.getByLabelText('Animation frames'), { target: { value: '49' } })
    fireEvent.change(screen.getByLabelText('Animation frames'), { target: { value: '50' } })
    fireEvent.click(screen.getByRole('button', { name: 'Save limits' }))
    expect(await screen.findByText('Emoji limits saved.')).toBeInTheDocument()
    expect(invokeBridge).toHaveBeenCalledWith('set_emoji_limits', {
      input: { serverId: 'a', imageBytes: 256 * 1024, emoji: 2000 },
    })
  })

  it('keeps edits when a limits event arrives and updates the rest', async () => {
    await openLimits()
    fireEvent.change(screen.getByLabelText('Image size'), { target: { value: '64' } })
    set.limits = { ...limits, frames: 20 }
    emit({ serverId: 'a', change: { kind: 'limits', limits: set.limits, ceilings } })
    await waitFor(() => expect(screen.getByLabelText('Animation frames')).toHaveValue('20'))
    expect(screen.getByLabelText('Image size')).toHaveValue('64')
  })

  it('shows a refusal from the server and returns to the Limits row', async () => {
    vi.mocked(invokeBridge).mockImplementation(async (command) => {
      if (command === 'get_emoji') return structuredClone(set)
      if (command === 'set_emoji_limits')
        throw {
          code: 'server_7',
          message: 'The limit is too high.',
          field: null,
          retryAfterMs: null,
        }
    })
    await openLimits()
    fireEvent.change(screen.getByLabelText('Adds per member'), { target: { value: '10' } })
    fireEvent.click(screen.getByRole('button', { name: 'Save limits' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('The limit is too high.')
    // The edit is still unsaved, so leaving asks first.
    fireEvent.click(screen.getByRole('button', { name: 'Back to Emoji' }))
    const guard = screen.getByRole('dialog', { name: 'Discard the emoji limit changes?' })
    expect(within(guard).getByRole('button', { name: 'Keep editing' })).toHaveFocus()
    fireEvent.click(within(guard).getByRole('button', { name: 'Keep editing' }))
    expect(screen.getByLabelText('Adds per member')).toHaveFocus()
    expect(screen.getByLabelText('Adds per member')).toHaveValue('10')
    fireEvent.click(screen.getByRole('button', { name: 'Back to Emoji' }))
    fireEvent.click(screen.getByRole('button', { name: 'Discard changes' }))
    expect(screen.getByRole('button', { name: 'Limits' })).toHaveFocus()
  })

  it.each([true, false])(
    'checks an interrupted save after reconnecting (made: %s)',
    async (made) => {
      const read = vi.mocked(invokeBridge).getMockImplementation()!
      const saves = vi.fn()
      vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
        if (command !== 'set_emoji_limits') return read(command, args)
        saves()
        if (made) set.limits = { ...set.limits!, addsPer10Minutes: 10 }
        return new Promise(() => {})
      })
      const page = (connected: boolean) => (
        <EmojiAdmin server={summary} view={view} connected={connected} />
      )
      const ui = render(page(true))
      await loaded()
      fireEvent.click(screen.getByRole('button', { name: 'Limits' }))
      const field = () => screen.getByLabelText('Adds per member')
      fireEvent.change(field(), { target: { value: '10' } })
      fireEvent.click(screen.getByRole('button', { name: 'Save limits' }))
      ui.rerender(page(false))
      expect(screen.getByRole('alert')).toHaveTextContent('Your changes may have been saved.')
      expect(field()).toHaveValue('10')
      expect(field()).toHaveAttribute('readonly')
      ui.rerender(page(true))
      await screen.findByText(
        made ? 'Emoji limits saved.' : 'Couldn’t save. Your changes are still here.',
      )
      expect(field()).toHaveValue('10')
      expect(saves).toHaveBeenCalledTimes(1)
    },
  )

  it('asks for a review when someone else changed the same limit while offline', async () => {
    const saves: unknown[] = []
    const read = vi.mocked(invokeBridge).getMockImplementation()!
    vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
      if (command !== 'set_emoji_limits') return read(command, args)
      const { input } = args as { input: { frames: number } }
      saves.push(input)
      return { ...set.limits!, frames: input.frames }
    })
    const page = (connected: boolean) => (
      <EmojiAdmin server={summary} view={view} connected={connected} />
    )
    const ui = render(page(true))
    await loaded()
    fireEvent.click(screen.getByRole('button', { name: 'Limits' }))
    fireEvent.change(screen.getByLabelText('Animation frames'), { target: { value: '40' } })
    ui.rerender(page(false))
    set.limits = { ...limits, frames: 20 }
    ui.rerender(page(true))
    await screen.findByText('Emoji limits changed. Editor unknown.')
    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'Review changes' })).toBeEnabled(),
    )
    expect(screen.getByRole('button', { name: 'Save limits' })).toBeDisabled()
    expect(screen.getByLabelText('Animation frames')).toHaveValue('40')
    fireEvent.click(screen.getByRole('button', { name: 'Review changes' }))
    const review = within(screen.getByRole('dialog', { name: 'Review emoji limits' }))
    expect(review.getByText('Both changed · Was 50')).toBeInTheDocument()
    expect(review.getByRole('radio', { name: 'Server · 20' })).toBeInTheDocument()
    fireEvent.click(review.getByRole('radio', { name: 'Mine · 40' }))
    fireEvent.click(review.getByRole('button', { name: 'Apply choices' }))
    expect(saves).toHaveLength(0)
    fireEvent.click(screen.getByRole('button', { name: 'Save limits' }))
    await screen.findByText('Emoji limits saved.')
    expect(saves).toEqual([{ serverId: 'a', frames: 40 }])
    expect(screen.queryByText('Review changes')).toBeNull()
  })

  it('keeps the edits when the first read after reconnecting fails, and reads again', async () => {
    const page = (connected: boolean) => (
      <EmojiAdmin server={summary} view={view} connected={connected} />
    )
    const ui = render(page(true))
    await loaded()
    fireEvent.click(screen.getByRole('button', { name: 'Limits' }))
    fireEvent.change(screen.getByLabelText('Animation frames'), { target: { value: '40' } })
    ui.rerender(page(false))
    const read = vi.mocked(invokeBridge).getMockImplementation()!
    let failures = 0
    vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
      if (command !== 'get_emoji' || failures) return read(command, args)
      failures++
      throw { code: 'client', message: 'Could not be read' }
    })
    ui.rerender(page(true))
    await waitFor(() => expect(failures).toBe(1))
    expect(screen.getByLabelText('Animation frames')).toHaveValue('40')
    await waitFor(() => expect(screen.getByRole('button', { name: 'Save limits' })).toBeEnabled(), {
      timeout: 3000,
    })
    expect(screen.getByLabelText('Animation frames')).toHaveValue('40')
  })

  it('compares only with limits that changed after they were edited', async () => {
    await openLimits()
    fireEvent.change(screen.getByLabelText('Animation frames'), { target: { value: '40' } })
    set.limits = { ...limits, imageBytes: 65536 }
    emit({ serverId: 'a', change: { kind: 'limits', limits: set.limits, ceilings } })
    await waitFor(() => expect(screen.getByLabelText('Image size')).toHaveValue('64'))
    // This edit starts from the value that is shown now.
    fireEvent.change(screen.getByLabelText('Image size'), { target: { value: '32' } })
    expect(screen.queryByText('Review changes')).toBeNull()
    expect(screen.getByRole('button', { name: 'Save limits' })).toBeEnabled()
  })

  it('leaves without asking when nothing is unsaved', async () => {
    await openLimits()
    fireEvent.click(screen.getByRole('button', { name: 'Back to Emoji' }))
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(screen.getByRole('button', { name: 'Limits' })).toHaveFocus()
  })

  it('sends only what changed since the last save, so another admin’s change stays', async () => {
    vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
      if (command === 'get_emoji') return structuredClone(set)
      if (command === 'set_emoji_limits') {
        const changes = { ...(args as { input: Record<string, unknown> }).input }
        delete changes.serverId
        set.limits = { ...set.limits!, ...changes }
        return { ...set.limits }
      }
    })
    await openLimits()
    fireEvent.change(screen.getByLabelText('Animation frames'), { target: { value: '40' } })
    fireEvent.click(screen.getByRole('button', { name: 'Save limits' }))
    await screen.findByText('Emoji limits saved.')
    expect(screen.getByLabelText('Animation frames')).toHaveValue('40')
    emit({ serverId: 'a', change: { kind: 'limits', limits: set.limits!, ceilings } })
    // Another admin sets 30.
    set.limits = { ...set.limits!, frames: 30 }
    emit({ serverId: 'a', change: { kind: 'limits', limits: set.limits, ceilings } })
    await waitFor(() => expect(screen.getByLabelText('Animation frames')).toHaveValue('30'))
    fireEvent.change(screen.getByLabelText('Adds per member'), { target: { value: '20' } })
    fireEvent.click(screen.getByRole('button', { name: 'Save limits' }))
    await waitFor(() =>
      expect(invokeBridge).toHaveBeenLastCalledWith('set_emoji_limits', {
        input: { serverId: 'a', addsPer10Minutes: 20 },
      }),
    )
  })

  it('reports nothing when Save has nothing to send', async () => {
    await openLimits()
    fireEvent.change(screen.getByLabelText('Animation frames'), { target: { value: '49' } })
    fireEvent.change(screen.getByLabelText('Animation frames'), { target: { value: '50' } })
    fireEvent.click(screen.getByRole('button', { name: 'Save limits' }))
    expect(screen.queryByText('Emoji limits saved.')).toBeNull()
    expect(
      screen.getByText('Changes apply to the next upload and are recorded in the audit log.'),
    ).toBeInTheDocument()
    expect(invokeBridge).not.toHaveBeenCalledWith('set_emoji_limits', expect.anything())
  })

  it('shows an image size that is not whole KiB exactly and sends it back unchanged', async () => {
    const exact = new Intl.NumberFormat(undefined, { maximumFractionDigits: 10 }).format(
      100_000 / 1024,
    )
    set.limits = { ...limits, imageBytes: 100_000 }
    await openLimits()
    const size = screen.getByLabelText('Image size')
    expect(size).toHaveValue(exact)
    expect(parseLimit(limitFields[0], exact)).toBe(100_000)
    expect(parseLimit(limitFields[0], n(97.6))).toBeNull()
    // Typed back exactly: not a change.
    fireEvent.change(size, { target: { value: '97' } })
    fireEvent.change(size, { target: { value: exact } })
    fireEvent.change(screen.getByLabelText('Adds per member'), { target: { value: '10' } })
    fireEvent.click(screen.getByRole('button', { name: 'Save limits' }))
    await screen.findByText('Emoji limits saved.')
    expect(invokeBridge).toHaveBeenCalledWith('set_emoji_limits', {
      input: { serverId: 'a', addsPer10Minutes: 10 },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Back to Emoji' }))
    expect(screen.getByRole('button', { name: 'Limits' })).toHaveAccessibleDescription(
      `${exact} KiB · 50 frames · ${n(1000)} emoji · 30 adds per 10 min`,
    )
  })
})
