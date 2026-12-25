import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { ServerSettings } from './ServerSettings'
import { validServerSettings } from './serverSettingsModel'
import { invokeBridge } from '../../lib/tauri'
import { receiveChatEvent } from '../chat/api'
import type { ServerSettingsView } from '../../lib/generated/ServerSettingsView'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
const original: ServerSettingsView = {
  fields: {
    name: 'Friends',
    description: 'Hello',
    iconId: null,
    publicIcon: false,
    profileSync: false,
    registrationMode: 'invite',
    serverPasswordRequired: false,
    revision: 'revision-1',
  },
  version: '0.1.0',
  fingerprint: 'AB:CD:EF',
  icon: null,
  iconWarning: null,
}
let current: ServerSettingsView
beforeEach(() => {
  current = structuredClone(original)
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command, args) => {
      if (command === 'get_server_settings') return structuredClone(current)
      if (command === 'upload_server_icon') return 'uploaded-icon'
      if (command === 'save_server_settings') {
        current = {
          ...current,
          fields: {
            ...(args as { fields: ServerSettingsView['fields'] }).fields,
            revision: 'revision-2',
          },
        }
        return structuredClone(current)
      }
    })
})
afterEach(cleanup)
const mount = (close = vi.fn()) =>
  render(<ServerSettings server="server" connected permitted close={close} />)
const changed = () =>
  act(() =>
    receiveChatEvent({
      serverId: 'server',
      occurredAtMs: 0,
      event: { kind: 'serverSettingsChanged' },
    }),
  )

it('applies live identity and logo changes without replacing the focused field or scrolling', async () => {
  mount()
  const name = await screen.findByDisplayValue('Friends')
  const dialog = screen.getByRole('dialog')
  dialog.scrollTop = 140
  name.focus()
  expect(screen.getByText(/^Connected members see name and icon/)).toBeVisible()
  current = {
    ...current,
    fields: {
      ...current.fields,
      revision: 'b',
      name: 'New friends',
      iconId: 'fresh',
      profileSync: true,
    },
    icon: 'data:image/png;base64,fresh',
  }
  changed()
  await waitFor(() => expect(name).toHaveValue('New friends'))
  expect(name).toHaveFocus()
  expect(dialog.scrollTop).toBe(140)
  expect(screen.getByAltText('Server icon preview')).toHaveAttribute('src', current.icon)
  expect(screen.getByLabelText(/^Offer profile sync/)).toBeChecked()
  expect(screen.queryByText('Review changes')).toBeNull()
})

it('reviews independent and competing changes, cancels, resets later choices, then saves separately', async () => {
  mount()
  const name = await screen.findByDisplayValue('Friends')
  const description = screen.getByLabelText(/^Description/)
  fireEvent.change(name, { target: { value: 'Friday Crew' } })
  fireEvent.change(description, { target: { value: 'Weekly rehearsals' } })
  const change = { actorName: 'Mina', changedAtMs: new Date().setHours(14, 32) }
  const previous = new Date(2022, 0, 3, 14, 26)
  current = {
    ...current,
    change,
    fields: { ...current.fields, name: 'Friday Games', revision: 'b', registrationMode: 'closed' },
    fieldChanges: [
      { field: 'name', actorName: 'Owen', actorUsername: 'owen', changedAtMs: previous.getTime() },
      { field: 'registrationMode', ...change, actorUsername: 'mina' },
    ],
  }
  changed()
  await screen.findByText('Mina changed these settings at 14:32.')
  const save = screen.getByRole('button', { name: 'Save settings' })
  expect(save).toBeDisabled()
  const open = screen.getByRole('button', { name: 'Review changes' })
  fireEvent.click(open)
  const review = () => screen.getByRole('dialog', { name: 'Review server settings' })
  expect(within(review()).getByText(/Owen \(@owen\).*2022.*14:26/)).toBeVisible()
  expect(within(review()).getByText('Mina (@mina) at 14:32')).toBeVisible()
  expect(screen.getByRole('radio', { name: 'Mine · Weekly rehearsals' })).toBeChecked()
  expect(screen.getByRole('radio', { name: 'Server · Closed' })).toBeChecked()
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
  expect(name).toHaveValue('Friday Crew')
  expect(save).toBeDisabled()
  fireEvent.click(open)
  fireEvent(review(), new Event('cancel', { cancelable: true }))
  expect(screen.queryByRole('dialog', { name: 'Review server settings' })).toBeNull()
  expect(screen.queryByRole('alertdialog')).toBeNull()
  fireEvent.click(open)
  const apply = screen.getByRole('button', { name: 'Apply choices' })
  expect(apply).toBeDisabled()
  fireEvent.click(screen.getByRole('radio', { name: 'Server · Friday Games' }))
  expect(apply).toBeEnabled()
  current = { ...current, fields: { ...current.fields, name: 'Sunday Games', revision: 'c' } }
  changed()
  await screen.findByRole('radio', { name: 'Server · Sunday Games' })
  expect(apply).toBeDisabled()
  fireEvent.click(screen.getByRole('radio', { name: 'Mine · Friday Crew' }))
  fireEvent.click(apply)
  expect(name).toHaveValue('Friday Crew')
  expect(description).toHaveValue('Weekly rehearsals')
  expect(screen.getByLabelText(/^Registration/)).toHaveValue('closed')
  expect(vi.mocked(invokeBridge).mock.calls.some(([c]) => c === 'save_server_settings')).toBe(false)
  fireEvent.click(save)
  await screen.findByText('Server settings saved.')
  expect(invokeBridge).toHaveBeenCalledWith('save_server_settings', {
    serverId: 'server',
    fields: {
      ...original.fields,
      name: 'Friday Crew',
      description: 'Weekly rehearsals',
      registrationMode: 'closed',
      revision: 'c',
    },
  })
})

it('retains a staged icon after a save races the server and exposes review without an event', async () => {
  mount()
  await screen.findByDisplayValue('Friends')
  fireEvent.change(screen.getByLabelText(/^Choose icon/), {
    target: { files: [new File(['mine'], 'icon.png', { type: 'image/png' })] },
  })
  const preview = (await screen.findByAltText('Server icon preview')).getAttribute('src')
  current = {
    ...current,
    fields: { ...current.fields, iconId: 'server', revision: 'b' },
    icon: 'data:image/png;base64,server',
  }
  vi.mocked(invokeBridge)
    .mockResolvedValueOnce('uploaded')
    .mockRejectedValueOnce({ code: 'conflict' })
  const save = screen.getByRole('button', { name: 'Save settings' })
  fireEvent.click(save)
  await screen.findByText(/Server settings were not saved/)
  fireEvent.click(await screen.findByRole('button', { name: 'Review changes' }))
  const review = within(screen.getByRole('dialog', { name: 'Review server settings' }))
  expect(review.getByText('Editor unknown')).toBeVisible()
  expect(
    review.getAllByAltText('Server icon preview').map((img) => img.getAttribute('src')),
  ).toEqual([preview, current.icon])
  fireEvent.click(review.getByRole('radio', { name: /Mine ·/ }))
  fireEvent.click(review.getByRole('button', { name: 'Apply choices' }))
  expect(screen.getByAltText('Server icon preview')).toHaveAttribute('src', preview)
  fireEvent.click(save)
  await screen.findByText('Server settings saved.')
  expect(
    vi.mocked(invokeBridge).mock.calls.filter(([c]) => c === 'upload_server_icon'),
  ).toHaveLength(1)
  expect(current.fields.iconId).toBe('uploaded')
})

it('validates character counts and only supported registration policies', () => {
  expect(validServerSettings({ ...original.fields, name: '😀'.repeat(100) })).toBe('')
  expect(validServerSettings({ ...original.fields, name: ' ' })).toContain('Name')
  expect(validServerSettings({ ...original.fields, name: '😀'.repeat(101) })).toContain('Name')
  expect(validServerSettings({ ...original.fields, description: 'x'.repeat(2049) })).toContain(
    'Description',
  )
  expect(validServerSettings({ ...original.fields, registrationMode: 'open' })).toBe('')
  expect(validServerSettings({ ...original.fields, registrationMode: 'unknown' })).toContain(
    'registration',
  )
})
it('loads identity, saves all fields with the revision and explains closed registration', async () => {
  mount()
  await screen.findByDisplayValue('Friends')
  expect(screen.getByText('AB:CD:EF')).toBeInTheDocument()
  expect(screen.getByRole('button', { name: 'Save settings' })).toBeDisabled()
  fireEvent.change(screen.getByLabelText('Server name'), { target: { value: ' New name ' } })
  fireEvent.change(screen.getByLabelText(/^Description/), { target: { value: '' } })
  fireEvent.change(screen.getByLabelText(/^Registration/), { target: { value: 'closed' } })
  expect(screen.getByText(/Existing members can still sign in/)).toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Save settings' }))
  await screen.findByText('Server settings saved.')
  expect(invokeBridge).toHaveBeenCalledWith('save_server_settings', {
    serverId: 'server',
    fields: { ...original.fields, name: 'New name', description: '', registrationMode: 'closed' },
  })
  expect(screen.getByRole('button', { name: 'Save settings' })).toBeDisabled()
})
it('saves the public logo choice independently of profile sync', async () => {
  mount()
  const checkbox = await screen.findByLabelText('Show logo before people join')
  expect(checkbox).not.toBeChecked()
  fireEvent.click(checkbox)
  fireEvent.click(screen.getByRole('button', { name: 'Save settings' }))
  await screen.findByText('Server settings saved.')
  expect(current.fields.publicIcon).toBe(true)
  expect(current.fields.profileSync).toBe(false)
})
it('enables encrypted relay hosting independently of the public logo', async () => {
  mount()
  const offer = await screen.findByLabelText(/Offer profile sync to members/)
  expect(offer).not.toBeChecked()
  fireEvent.click(offer)
  fireEvent.click(screen.getByRole('button', { name: 'Save settings' }))
  await screen.findByText('Server settings saved.')
  expect(current.fields.profileSync).toBe(true)
  expect(current.fields.publicIcon).toBe(false)
})

it('preserves denied and conflicting drafts and explicitly discards them on reload', async () => {
  mount()
  await screen.findByDisplayValue('Friends')
  fireEvent.change(screen.getByLabelText('Server name'), { target: { value: 'Draft' } })
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'save_server_settings')
      throw new Error('Settings changed. Reload before saving.')
    return structuredClone({ ...current, fields: { ...current.fields, name: 'Remote edit' } })
  })
  fireEvent.click(screen.getByRole('button', { name: 'Save settings' }))
  await screen.findByText('Settings changed. Reload before saving.')
  expect(screen.getByLabelText('Server name')).toHaveValue('Draft')
  fireEvent.click(screen.getByRole('button', { name: 'Reload settings' }))
  expect(screen.getByRole('alertdialog')).toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Keep editing' }))
  expect(screen.getByLabelText('Server name')).toHaveValue('Draft')
  fireEvent.click(screen.getByRole('button', { name: 'Reload settings' }))
  fireEvent.click(screen.getByRole('button', { name: 'Discard changes' }))
  await screen.findByDisplayValue('Remote edit')
})
it('requires discarding a dirty draft before closing', async () => {
  const close = vi.fn()
  mount(close)
  await screen.findByDisplayValue('Friends')
  fireEvent.change(screen.getByLabelText('Server name'), { target: { value: 'Unsaved' } })
  fireEvent.click(screen.getByRole('button', { name: 'Close' }))
  expect(close).not.toHaveBeenCalled()
  fireEvent.click(screen.getByRole('button', { name: 'Discard changes' }))
  expect(close).toHaveBeenCalledOnce()
})
it('uploads the selected raster only on save and keeps its identifier after a failed save', async () => {
  mount()
  await screen.findByDisplayValue('Friends')
  fireEvent.change(screen.getByLabelText(/^Choose icon/), {
    target: { files: [new File(['png'], 'icon.png', { type: 'image/png' })] },
  })
  await screen.findByAltText('Server icon preview')
  expect(
    vi.mocked(invokeBridge).mock.calls.some(([command]) => command === 'upload_server_icon'),
  ).toBe(false)
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'upload_server_icon') return 'uploaded-icon'
    if (command === 'save_server_settings') throw new Error('Permission denied')
    return structuredClone(current)
  })
  fireEvent.click(screen.getByRole('button', { name: 'Save settings' }))
  await screen.findByText('Permission denied')
  expect(invokeBridge).toHaveBeenCalledWith('save_server_settings', {
    serverId: 'server',
    fields: { ...original.fields, iconId: 'uploaded-icon' },
  })
  fireEvent.click(screen.getByRole('button', { name: 'Save settings' }))
  await waitFor(() =>
    expect(
      vi.mocked(invokeBridge).mock.calls.filter(([c]) => c === 'save_server_settings'),
    ).toHaveLength(2),
  )
  expect(
    vi.mocked(invokeBridge).mock.calls.filter(([c]) => c === 'upload_server_icon'),
  ).toHaveLength(1)
})
it('rejects unsupported icon files and allows removing an existing icon', async () => {
  current = {
    ...current,
    fields: { ...current.fields, iconId: 'existing' },
    icon: 'data:image/png;base64,AAAA',
  }
  mount()
  await screen.findByDisplayValue('Friends')
  fireEvent.change(screen.getByLabelText(/^Choose icon/), {
    target: { files: [new File(['svg'], 'icon.svg', { type: 'image/svg+xml' })] },
  })
  await screen.findByText('Choose a PNG, JPEG or WebP image up to 2 MiB.')
  fireEvent.click(screen.getByRole('button', { name: 'Remove icon' }))
  fireEvent.click(screen.getByRole('button', { name: 'Save settings' }))
  await screen.findByText('Server settings saved.')
  expect(current.fields.iconId).toBeNull()
})
it('keeps edits read-only while offline and hides forms without permission', async () => {
  const ui = mount()
  fireEvent.change(await screen.findByDisplayValue('Friends'), { target: { value: 'Mine' } })
  ui.rerender(<ServerSettings server="server" connected={false} permitted close={() => {}} />)
  expect(screen.getByLabelText('Server name')).toHaveValue('Mine')
  expect(screen.getByLabelText('Server name')).toHaveAttribute('readonly')
  expect(screen.getByRole('combobox', { name: /Registration/ })).toBeDisabled()
  expect(screen.getByRole('button', { name: 'Save settings' })).toBeDisabled()
  ui.rerender(<ServerSettings server="server" connected permitted close={() => {}} />)
  expect(screen.getByRole('button', { name: 'Save settings' })).toBeDisabled()
  await waitFor(() => expect(screen.getByRole('button', { name: 'Save settings' })).toBeEnabled())
  expect(screen.getByLabelText('Server name')).toHaveValue('Mine')
  expect(current.fields.name).toBe('Friends')
  ui.rerender(<ServerSettings server="server" connected permitted={false} close={() => {}} />)
  expect(screen.queryByLabelText('Server name')).not.toBeInTheDocument()
  expect(screen.getByRole('alert')).toHaveTextContent('Connect with Manage server')
})

it.each([true, false])('checks an interrupted save after reconnecting (made: %s)', async (made) => {
  const ui = mount()
  fireEvent.change(await screen.findByDisplayValue('Friends'), { target: { value: ' Mine ' } })
  const answer = vi.mocked(invokeBridge).getMockImplementation()!
  const saves = vi.fn()
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    if (command !== 'save_server_settings') return answer(command, args)
    saves()
    if (made) await answer(command, args)
    return new Promise(() => {})
  })
  fireEvent.click(screen.getByRole('button', { name: 'Save settings' }))
  await waitFor(() => expect(saves).toHaveBeenCalled())
  ui.rerender(<ServerSettings server="server" connected={false} permitted close={() => {}} />)
  expect(screen.getByRole('alert')).toHaveTextContent('Your changes may have been saved.')
  expect(screen.queryByText('Server settings saved.')).toBeNull()
  ui.rerender(<ServerSettings server="server" connected permitted close={() => {}} />)
  await screen.findByText(
    made ? 'Server settings saved.' : 'Couldn’t save. Your changes are still here.',
  )
  expect(screen.getByLabelText('Server name')).toHaveValue(made ? 'Mine' : ' Mine ')
  expect(saves).toHaveBeenCalledTimes(1)
})

it('opens without a password by default and confirms the audience before saving', async () => {
  mount()
  fireEvent.change(await screen.findByRole('combobox', { name: /Registration/ }), {
    target: { value: 'open' },
  })
  expect(screen.getByRole('checkbox', { name: /Require a server password/ })).not.toBeChecked()
  expect(document.querySelector('input[type=password]')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Save settings' }))
  expect(current.fields.registrationMode).toBe('invite')
  fireEvent.click(screen.getByRole('button', { name: 'Open registration' }))
  await waitFor(() => expect(current.fields.registrationMode).toBe('open'))
  expect(current.fields.serverPasswordRequired).toBe(false)
  expect(
    vi.mocked(invokeBridge).mock.calls.find(([cmd]) => cmd === 'save_server_settings')?.[1],
  ).not.toHaveProperty('serverPassword')
})
it('adds a write-only password, then confirms before removing it', async () => {
  current.fields.registrationMode = 'open'
  mount()
  fireEvent.click(await screen.findByRole('checkbox', { name: /Require a server password/ }))
  const save = screen.getByRole('button', { name: 'Save settings' })
  expect(save).toBeDisabled()
  fireEvent.change(document.querySelector('input[type=password]')!, {
    target: { value: 'example only' },
  })
  fireEvent.click(save)
  await waitFor(() => expect(current.fields.serverPasswordRequired).toBe(true))
  expect(current.fields).not.toHaveProperty('serverPassword')
  expect(invokeBridge).toHaveBeenCalledWith(
    'save_server_settings',
    expect.objectContaining({ serverPassword: 'example only' }),
  )
  await waitFor(() => expect(document.querySelector('input[type=password]')).toBeNull())
  fireEvent.click(screen.getByRole('checkbox', { name: /Require a server password/ }))
  fireEvent.click(save)
  expect(current.fields.serverPasswordRequired).toBe(true)
  fireEvent.click(screen.getByRole('button', { name: 'Remove password' }))
  await waitFor(() => expect(current.fields.serverPasswordRequired).toBe(false))
})

it.each(['the connection drops', 'the upload gets no answer'])(
  'keeps a new icon that was never saved because %s',
  async (how) => {
    const ui = mount()
    await screen.findByDisplayValue('Friends')
    fireEvent.change(screen.getByLabelText(/^Choose icon/), {
      target: { files: [new File(['mine'], 'icon.png', { type: 'image/png' })] },
    })
    const icon = async () => (await screen.findByAltText('Server icon preview')).getAttribute('src')
    const chosen = await icon()
    const answer = vi.mocked(invokeBridge).getMockImplementation()!
    vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
      if (command !== 'upload_server_icon') return answer(command, args)
      if (how === 'the connection drops') return new Promise(() => {})
      throw { code: 'timeout', message: 'Timed out' }
    })
    fireEvent.click(screen.getByRole('button', { name: 'Save settings' }))
    if (how === 'the connection drops') {
      ui.rerender(<ServerSettings server="server" connected={false} permitted close={() => {}} />)
      expect(screen.queryByText(/may have been saved/)).toBeNull()
      ui.rerender(<ServerSettings server="server" connected permitted close={() => {}} />)
    }
    await waitFor(() => expect(screen.getByRole('button', { name: 'Save settings' })).toBeEnabled())
    expect(screen.getByRole('alert')).toHaveTextContent(
      'Couldn’t save. Your changes are still here.',
    )
    expect(screen.queryByText('Server settings saved.')).toBeNull()
    expect(await icon()).toBe(chosen)
    vi.mocked(invokeBridge).mockImplementation(answer)
    fireEvent.click(screen.getByRole('button', { name: 'Save settings' }))
    await screen.findByText('Server settings saved.')
    expect(current.fields.iconId).toBe('uploaded-icon')
  },
)
