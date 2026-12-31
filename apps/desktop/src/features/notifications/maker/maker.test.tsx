import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { stopPreview } from '../api'
import * as api from './api'
import {
  Waveform,
  firstPart,
  formatTime,
  lengthOf,
  matchSound,
  movePart,
  parseTime,
  typePart,
} from './model'
import { SoundPackMaker } from './SoundPackMaker'

vi.mock('./api')
vi.mock('../api', () => ({ stopPreview: vi.fn(async () => {}) }))
vi.mock('../../onboarding/localProfile', () => ({ getLocalProfile: async () => 'Jules' }))

const empty = { name: '', author: '', started: false, sounds: {} }
/** Silent for `quiet` seconds, then loud until `length`. */
const peaks = (quiet: number, length: number) =>
  Array.from({ length: length * 100 }, (_, i) => (i < quiet * 100 ? 0 : 200))
const file = (name: string) => new File(['x'], name)

beforeEach(() => {
  vi.mocked(api.soundDraft).mockResolvedValue(structuredClone(empty))
  vi.mocked(api.readFile).mockImplementation(async (file, _signal, onProgress) => {
    if (file.name.endsWith('.wma')) throw { message: 'Sideband can’t read this file.' }
    const length = file.name.startsWith('long') ? 14 : 1
    onProgress({ length, peaks: peaks(length > 5 ? 2 : 0, length) })
    return length
  })
  vi.mocked(api.cutSound).mockImplementation(async (_p, _c, _f, part) => part.end - part.start)
})
afterEach(() => {
  cleanup()
  vi.resetAllMocks()
})

it('finds the event in a file name', () => {
  const names = {
    'join.wav': 'join',
    'User Joined Your Channel.mp3': 'join',
    'youWereKicked.wav': 'kicked',
    'you_were_banned.mp3': 'banned',
    'mic-unmuted.ogg': 'unmute',
    'mic-muted.ogg': 'mute',
    'direct-message.wav': 'directMessage',
    'channel-message.wav': 'channelMessage',
    'connection lost.wav': 'lost',
    'reconnected.wav': 'restored',
    'airhorn.mp3': undefined,
    'banner.mp3': undefined,
  }
  for (const [name, sound] of Object.entries(names)) expect(matchSound(name), name).toBe(sound)
})

it('writes and reads times', () => {
  expect(formatTime(2.6, 14)).toBe('2.6')
  expect(formatTime(59.96, 70)).toBe('1:00.0')
  expect(formatTime(8587.6, 21600)).toBe('2:23:07.6')
  for (const [text, time] of [
    ['2:23:07.6', 8587.6],
    ['1:05', 65],
    ['3,5', 3.5],
    ['', undefined],
    ['1:2:3:4', undefined],
    ['-1', undefined],
  ] as const)
    expect(parseTime(text), text).toBe(time)
  expect([1.25, 125, 21600, 5400].map(lengthOf)).toEqual(['1.3 s', '2 min', '6 h', '1 h 30 min'])
})

it('keeps a part between a tenth of a second and five, within the file', () => {
  const part = { start: 2, end: 4 }
  expect(movePart(part, 'both', -3, 10)).toEqual({ start: 0, end: 2 })
  expect(movePart(part, 'both', 99, 10)).toEqual({ start: 8, end: 10 })
  expect(movePart(part, 'end', 99, 20)).toEqual({ start: 2, end: 7 })
  expect(movePart(part, 'end', 0, 20)).toEqual({ start: 2, end: 2.1 })
  expect(movePart({ start: 6, end: 9 }, 'start', 0, 20)).toEqual({ start: 4, end: 9 })
  // A typed time far away takes the other end along.
  expect(typePart(part, 'start', 100, 200)).toEqual({ start: 100, end: 102 })
  expect(typePart(part, 'end', 100, 200)).toEqual({ start: 98, end: 100 })
  expect(typePart(part, 'end', 3, 200)).toEqual({ start: 2, end: 3 })
})

it('begins at the first sound', () => {
  const wave = new Waveform()
  for (let i = 0; i < 3; i++) wave.add(peaks(30, 40))
  expect(wave.count).toBe(12000)
  expect(firstPart(wave, 120)).toEqual({ start: 30, end: 35 })
  expect(wave.between(0, 1)).toBe(0)
  expect(wave.between(29, 31)).toBe(1)
  expect(wave.between(121, 122)).toBeUndefined()
})

async function open(pack: string | null = null) {
  const onSaved = vi.fn()
  const onClose = vi.fn()
  render(<SoundPackMaker pack={pack} onClose={onClose} onSaved={onSaved} />)
  await waitFor(() => expect(screen.getByLabelText('Name')).toBeEnabled())
  const add = (...names: string[]) =>
    fireEvent.change(screen.getByLabelText('Audio files'), { target: { files: names.map(file) } })
  return { add, onSaved, onClose }
}
const button = (name: string) => screen.getByRole('button', { name })

it('places files by name, asks about the rest and saves the pack', async () => {
  const { add, onSaved } = await open()
  expect(screen.getByLabelText('Made by')).toHaveValue('Jules')
  expect(button('Save and use')).toBeDisabled()
  // Opening it starts no draft.
  expect(api.nameDraft).not.toHaveBeenCalled()

  add('join.mp3', 'airhorn.mp3', 'old.wma', 'joined-again.mp3')
  await screen.findByText('join.mp3 · 1.0 s')
  const waiting = await screen.findByRole('group', { name: '3 files need a look' })
  expect(await within(waiting).findByRole('alert')).toHaveTextContent('can’t read')
  fireEvent.click(button('Dismiss old.wma'))
  const use = screen.getByLabelText('Use airhorn.mp3 for')
  // Events that have a sound aren't offered.
  expect(within(use).queryByText('Joined voice')).toBeNull()
  fireEvent.change(use, { target: { value: 'banned' } })
  await screen.findByText('airhorn.mp3 · 1.0 s')
  fireEvent.change(screen.getByLabelText('Use joined-again.mp3 for'), { target: { value: 'drop' } })
  expect(screen.queryByText(/a look$/)).toBeNull()

  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Basement' } })
  const made = { id: 'x', name: 'Basement', author: 'Jules', sounds: [] }
  vi.mocked(api.saveDraft).mockResolvedValue(made)
  fireEvent.click(button('Save and use'))
  await waitFor(() => expect(onSaved).toHaveBeenCalledWith(made))
  expect(api.nameDraft).toHaveBeenLastCalledWith(null, 'Basement', 'Jules')
})

it('opens a long file to choose a part, with keys and typed times', async () => {
  const { add } = await open()
  add('long join.mp3')
  const edit = await screen.findByRole('group', { name: 'Part to play' })
  const cut = () => vi.mocked(api.cutSound).mock.lastCall![3]
  await waitFor(() => expect(cut()).toEqual({ start: 2, end: 7 }))
  await screen.findByText('long join.mp3 · plays 5.0 s of 14.0 s')

  const end = within(edit).getByRole('slider', { name: 'End of the sound' })
  fireEvent.keyDown(end, { key: 'ArrowLeft', shiftKey: true })
  fireEvent.keyUp(end, { key: 'ArrowLeft' })
  await waitFor(() => expect(cut()).toEqual({ start: 2, end: 6 }))
  const start = within(edit).getByLabelText('Start')
  fireEvent.change(start, { target: { value: '9' } })
  fireEvent.keyDown(start, { key: 'Enter' })
  await waitFor(() => expect(cut()).toEqual({ start: 9, end: 13 }))

  fireEvent.click(within(edit.closest('.maker-edit') as HTMLElement).getByText('Remove'))
  await waitFor(() => expect(api.clearSound).toHaveBeenCalledWith(null, 'join'))
  expect(button('Choose a file for Joined voice')).toBeInTheDocument()
})

it('only keeps the last of several cuts, in order', async () => {
  const { add } = await open()
  add('join.mp3')
  await screen.findByText('join.mp3 · 1.0 s')
  let finish = () => {}
  vi.mocked(api.cutSound).mockImplementationOnce(
    () => new Promise((resolve) => (finish = () => resolve(0.5))),
  )
  fireEvent.click(button('Edit Joined voice'))
  const end = screen.getByRole('slider', { name: 'End of the sound' })
  for (let i = 0; i < 3; i++) {
    fireEvent.keyDown(end, { key: 'ArrowLeft' })
    fireEvent.keyUp(end, { key: 'ArrowLeft' })
    await act(async () => {})
  }
  expect(api.cutSound).toHaveBeenCalledTimes(2)
  await act(async () => finish())
  await waitFor(() => expect(api.cutSound).toHaveBeenCalledTimes(3))
  await screen.findByText('join.mp3 · plays 0.7 s of 1.0 s')
})

it('goes on with a draft, and discards it only when asked twice', async () => {
  vi.mocked(api.soundDraft).mockResolvedValue({
    name: 'Radio',
    author: 'Mina',
    started: true,
    sounds: { mute: { file: 'click.wav', length: 0.1 } },
  })
  const { onClose } = await open('abc')
  expect(screen.getByLabelText('Name')).toHaveValue('Radio')
  fireEvent.click(button('Edit Mute'))
  expect(screen.getByText(/choose the file again/)).toBeInTheDocument()
  fireEvent.click(button('Preview Mute'))
  await waitFor(() => expect(api.playDraftSound).toHaveBeenCalledWith('abc', 'mute'))
  fireEvent.click(button('Discard draft'))
  expect(api.discardDraft).not.toHaveBeenCalled()
  fireEvent.click(button('Discard'))
  await waitFor(() => expect(onClose).toHaveBeenCalled())
  expect(api.discardDraft).toHaveBeenCalledWith('abc')
})

it('stops a file that has no place yet, without an error', async () => {
  const { add } = await open()
  add('airhorn.mp3')
  vi.mocked(api.playFile).mockImplementation(
    (_file, _part, signal) =>
      new Promise((_, reject) =>
        signal.addEventListener('abort', () => reject({ code: 'sound_stopped', message: 'Gone' })),
      ),
  )
  await waitFor(() => expect(button('Play airhorn.mp3')).toBeEnabled())
  fireEvent.click(button('Play airhorn.mp3'))
  await waitFor(() => expect(api.playFile).toHaveBeenCalled())
  fireEvent.click(button('Stop airhorn.mp3'))
  await act(async () => {})
  expect(button('Play airhorn.mp3')).toBeInTheDocument()
  expect(stopPreview).toHaveBeenCalledOnce()
  expect(screen.queryByRole('alert')).toBeNull()
})

it('keeps the pack open when a sound can’t be saved', async () => {
  const { add, onSaved } = await open()
  add('join.mp3')
  await screen.findByText('join.mp3 · 1.0 s')
  vi.mocked(api.nameDraft).mockRejectedValue({ message: 'The draft can’t be saved.' })
  fireEvent.click(button('Save and use'))
  expect(await screen.findByRole('alert')).toHaveTextContent('The draft can’t be saved.')
  expect(onSaved).not.toHaveBeenCalled()
  expect(api.saveDraft).not.toHaveBeenCalled()
})
