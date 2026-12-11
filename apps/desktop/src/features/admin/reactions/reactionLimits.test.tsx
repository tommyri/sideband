import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { ServerSettings } from '../ServerSettings'
import { invokeBridge } from '../../../lib/tauri'
import type { ReactionLimitsView } from '../../../lib/generated/ReactionLimitsView'
import type { ServerSettingsView } from '../../../lib/generated/ServerSettingsView'
import { limitError, parseLimit } from './model'

vi.mock('../../../lib/tauri', () => ({ invokeBridge: vi.fn() }))

const settings: ServerSettingsView = {
  fields: {
    name: 'Night Shift',
    description: '',
    iconId: null,
    publicIcon: false,
    profileSync: false,
    registrationMode: 'invite',
    revision: 'revision-1',
  },
  version: '0.1.0',
  fingerprint: 'AB:CD:EF',
  icon: null,
  iconWarning: null,
}
let limits: ReactionLimitsView
let setLimits: (input: Record<string, unknown>) => Promise<ReactionLimitsView>
const calls = (command: string) =>
  vi.mocked(invokeBridge).mock.calls.filter(([name]) => name === command)

beforeEach(() => {
  limits = {
    limits: { emojiPerMessage: 50, perMember: 23 },
    ceilings: { emojiPerMessage: 100, perMember: 50 },
  }
  setLimits = async (input) => {
    limits = {
      ...limits,
      limits: {
        emojiPerMessage: (input.emojiPerMessage as number) ?? limits.limits.emojiPerMessage,
        perMember: (input.perMember as number) ?? limits.limits.perMember,
      },
    }
    return structuredClone(limits)
  }
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command, args) => {
      if (command === 'get_server_settings') return structuredClone(settings)
      if (command === 'get_reaction_limits') return structuredClone(limits)
      if (command === 'set_reaction_limits')
        return setLimits((args as { input: Record<string, unknown> }).input)
    })
})
afterEach(cleanup)

const mount = (reactions = true, close = vi.fn()) =>
  render(<ServerSettings server="s" connected permitted reactions={reactions} close={close} />)
const field = (name: string) => screen.getByRole('textbox', { name })
const save = () =>
  within(screen.getByRole('region', { name: 'Reactions' })).getByRole('button', {
    name: 'Save reaction limits',
  })

it('accepts whole numbers in range only', () => {
  expect(parseLimit(' 42 ')).toBe(42)
  expect(parseLimit('4.5')).toBeNull()
  expect(limitError('100', 100)).toBe('')
  expect(limitError('0', 100)).toBe('Enter a number from 1 to 100.')
  expect(limitError('101', 100)).toBe('Enter a number from 1 to 100.')
  expect(limitError('', 50)).toBe('Enter a number from 1 to 50.')
})

it('shows the limits in force with their units and ranges', async () => {
  mount()
  expect(await screen.findByText('Loading reaction limits…')).toBeInTheDocument()
  const emoji = await screen.findByRole('textbox', { name: 'Different emoji per message' })
  expect(emoji).toHaveValue('50')
  expect(field('Reactions per member')).toHaveValue('23')
  expect(screen.getByText('1 to 100')).toBeInTheDocument()
  expect(screen.getByText('1 to 50')).toBeInTheDocument()
  expect(screen.getByText('emoji')).toBeInTheDocument()
  expect(screen.getByText('per message')).toBeInTheDocument()
  expect(screen.getByText('The server operator sets each maximum.')).toBeInTheDocument()
  expect(
    screen.getByText(
      'Limits for each message. Any number of members can add the same emoji. Lowering a limit keeps reactions already on messages.',
    ),
  ).toBeInTheDocument()
})

it('is hidden without the reactions feature', async () => {
  mount(false)
  await screen.findByDisplayValue('Night Shift')
  expect(screen.queryByRole('region', { name: 'Reactions' })).toBeNull()
  expect(calls('get_reaction_limits')).toHaveLength(0)
})

it('shows the range in Alert above the maximum and moves focus there on save', async () => {
  mount()
  const emoji = await screen.findByRole('textbox', { name: 'Different emoji per message' })
  fireEvent.change(emoji, { target: { value: '120' } })
  fireEvent.click(save())
  expect(emoji).toHaveFocus()
  expect(emoji).toHaveAttribute('aria-invalid', 'true')
  expect(screen.getByText('Enter a number from 1 to 100.')).toHaveClass('reaction-limit-error')
  expect(calls('set_reaction_limits')).toHaveLength(0)
})

it('sends only the changed field and follows the server after saving', async () => {
  mount()
  const member = await screen.findByRole('textbox', { name: 'Reactions per member' })
  fireEvent.change(field('Different emoji per message'), { target: { value: '50' } })
  fireEvent.change(member, { target: { value: '10' } })
  fireEvent.click(save())
  await screen.findByText('Reaction limits saved.')
  // Nothing is left to discard.
  await act(async () => {})
  expect(calls('set_reaction_limits')[0]![1]).toEqual({ input: { serverId: 's', perMember: 10 } })
  expect(member).toHaveValue('10')
  // The edit is cleared: a later change on the server shows.
  limits = { ...limits, limits: { emojiPerMessage: 50, perMember: 12 } }
  fireEvent.click(screen.getByRole('button', { name: 'Reload settings' }))
  await waitFor(() => expect(field('Reactions per member')).toHaveValue('12'))
})

it('keeps the edits and says why when saving fails', async () => {
  setLimits = () => Promise.reject(new Error('The server refused the change.'))
  mount()
  const member = await screen.findByRole('textbox', { name: 'Reactions per member' })
  fireEvent.change(member, { target: { value: '10' } })
  fireEvent.click(save())
  expect(await screen.findByRole('alert')).toHaveTextContent('The server refused the change.')
  expect(member).toHaveValue('10')
})

it('says why when the limits cannot load', async () => {
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'get_server_settings') return structuredClone(settings)
    if (command === 'get_reaction_limits') throw new Error('Night Shift is not connected.')
  })
  mount()
  expect(await screen.findByRole('alert')).toHaveTextContent('Night Shift is not connected.')
})

it('asks before closing with unsaved limits', async () => {
  const close = vi.fn()
  mount(true, close)
  const member = await screen.findByRole('textbox', { name: 'Reactions per member' })
  fireEvent.change(member, { target: { value: '10' } })
  fireEvent.click(screen.getByRole('button', { name: 'Close' }))
  expect(close).not.toHaveBeenCalled()
  expect(screen.getByRole('alertdialog', { name: 'Discard unsaved settings' })).toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Discard changes' }))
  expect(close).toHaveBeenCalled()
})

it('keeps Save reaction limits off until something is edited, beside the dialog’s own Save settings', async () => {
  mount()
  const member = await screen.findByRole('textbox', { name: 'Reactions per member' })
  expect(save()).toBeDisabled()
  expect(screen.getAllByRole('button', { name: 'Save settings' })).toHaveLength(1)
  fireEvent.change(member, { target: { value: '10' } })
  expect(save()).toBeEnabled()
  fireEvent.change(member, { target: { value: '23' } })
  expect(save()).toBeDisabled()
})

it('compares the edits with the limits in force when saving', async () => {
  mount()
  const emoji = await screen.findByRole('textbox', { name: 'Different emoji per message' })
  // Another admin lowers the emoji limit while this one edits.
  limits = { ...limits, limits: { emojiPerMessage: 40, perMember: 23 } }
  // This admin types 50 again: what the field showed, not what is in force.
  fireEvent.change(emoji, { target: { value: '5' } })
  fireEvent.change(emoji, { target: { value: '50' } })
  fireEvent.change(field('Reactions per member'), { target: { value: '10' } })
  fireEvent.click(save())
  await screen.findByText('Reaction limits saved.')
  expect(calls('set_reaction_limits')[0]![1]).toEqual({
    input: { serverId: 's', emojiPerMessage: 50, perMember: 10 },
  })
})

it('reads the limits again after a refused save', async () => {
  setLimits = () => Promise.reject(new Error('The server refused the change.'))
  mount()
  const member = await screen.findByRole('textbox', { name: 'Reactions per member' })
  const reads = calls('get_reaction_limits').length
  fireEvent.change(member, { target: { value: '10' } })
  limits = { ...limits, limits: { emojiPerMessage: 45, perMember: 23 } }
  fireEvent.click(save())
  await screen.findByRole('alert')
  await waitFor(() => expect(field('Different emoji per message')).toHaveValue('45'))
  expect(calls('get_reaction_limits').length).toBeGreaterThan(reads + 1)
  expect(member).toHaveValue('10')
})
