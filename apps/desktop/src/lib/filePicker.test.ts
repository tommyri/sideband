import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { extensionsFor, installFilePicker } from './filePicker'
import { invokeBridge } from './tauri'

vi.mock('./tauri', () => ({ isTauri: () => true, invokeBridge: vi.fn() }))

let uninstall = () => {}
let needed = true
let chosen: Record<string, string | null> = {}
const input = document.createElement('input')
const changed = vi.fn(() => [...(input.files ?? [])])
const opened = () =>
  vi.mocked(invokeBridge).mock.calls.filter(([command]) => command === 'choose_files')

beforeEach(async () => {
  needed = true
  chosen = {}
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command, args) => {
      if (command === 'needs_native_picker') return needed
      if (command === 'choose_files') return Object.keys(chosen)
      const content = Object.values(chosen)[args!.index as number]
      if (content == null) throw new Error('unreadable')
      return new TextEncoder().encode(content).buffer
    })
  changed.mockClear()
  // jsdom has no DataTransfer, and its `files` takes only its own list.
  vi.stubGlobal(
    'DataTransfer',
    class {
      files: File[] = []
      items = { add: (file: File) => this.files.push(file) }
    },
  )
  Object.defineProperty(input, 'files', { value: null, writable: true, configurable: true })
  input.type = 'file'
  input.accept = ''
  input.multiple = false
  input.onchange = changed
  document.body.append(input)
})
afterEach(() => {
  uninstall()
  input.remove()
  vi.unstubAllGlobals()
})
async function install() {
  uninstall = installFilePicker()
  await Promise.resolve()
}
/** Whether the web view would go on to open its own dialog. */
const click = () =>
  input.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))

it('gives a field the files chosen in the native dialog', async () => {
  chosen = { 'me.JPG': 'photo', 'notes.txt': 'text' }
  input.multiple = true
  await install()
  expect(click()).toBe(false)
  await vi.waitFor(() => expect(changed).toHaveBeenCalledOnce())
  const files = changed.mock.results[0]!.value as File[]
  expect(files.map(({ name, type, size }) => [name, type, size])).toEqual([
    ['me.JPG', 'image/jpeg', 5],
    ['notes.txt', '', 4],
  ])
  expect(opened()).toEqual([['choose_files', { extensions: [], multiple: true }]])
})

it('leaves the field alone when nothing was chosen, and opens again', async () => {
  await install()
  click()
  click()
  await vi.waitFor(() => expect(opened()).toHaveLength(1))
  await new Promise((done) => setTimeout(done))
  expect(changed).not.toHaveBeenCalled()
  click()
  expect(opened()).toHaveLength(2)
})

it('hands over a file that cannot be read as an empty one', async () => {
  chosen = { 'locked.png': null }
  await install()
  click()
  await vi.waitFor(() => expect(changed).toHaveBeenCalledOnce())
  expect((changed.mock.results[0]!.value as File[])[0]!.size).toBe(0)
})

it('lets the web view open its own dialog when that works', async () => {
  needed = false
  await install()
  expect(click()).toBe(true)
  expect(opened()).toHaveLength(0)
})

it('filters by what the field accepts', () => {
  expect(extensionsFor('image/png,image/jpeg,image/webp')).toEqual([
    'png',
    'jpg',
    'jpeg',
    'jfif',
    'webp',
  ])
  expect(extensionsFor('.wav,audio/wav')).toEqual(['wav'])
  expect(extensionsFor('')).toEqual([])
  expect(extensionsFor('image/png,video/*')).toEqual([])
})
