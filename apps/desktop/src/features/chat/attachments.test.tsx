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
import { useUploads } from './useUploads'
import type { Period } from '../storage/api'
import { receiveChatEvent } from './api'
import { Composer } from './Composer'
import { MessageFiles } from './MessageFiles'
import { invokeBridge } from '../../lib/tauri'
import { sendMessage } from '../../lib/api'
import { autoKind, fileSize, mediaKind, MAX_FILE_BYTES } from './attachments'
import { useDisplay } from '../display/preferences'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(async () => 'uploaded-id') }))
vi.mock('../../lib/api', () => ({ sendMessage: vi.fn(async () => 'sent') }))
function file(name = 'notes.txt') {
  const value = new File(['hello'], name, { type: 'text/plain' })
  Object.defineProperty(value, 'arrayBuffer', {
    value: async () => new TextEncoder().encode('hello').buffer,
  })
  return value
}
beforeEach(() => {
  vi.mocked(invokeBridge).mockReset().mockResolvedValue('uploaded-id')
  vi.mocked(sendMessage).mockClear()
})
afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
  useDisplay.setState({ autoMedia: true, linkPreviews: true })
})
it('uploads file-only messages and keeps uploads when sending fails', async () => {
  vi.mocked(sendMessage).mockRejectedValueOnce(new Error('Disconnected')).mockResolvedValue('sent')
  render(
    <Composer
      server="server"
      channel="channel"
      disabled={false}
      canAttach
      draftIdentity="file-send"
      target={null}
      cancel={() => {}}
      sent={() => {}}
    />,
  )
  fireEvent.change(screen.getByLabelText('Attach files'), { target: { files: [file()] } })
  await waitFor(() => expect(screen.getByRole('button', { name: 'Send' })).toBeEnabled())
  fireEvent.click(screen.getByRole('button', { name: 'Send' }))
  await screen.findByText(/Disconnected/)
  expect(screen.getByText('notes.txt · 5 B')).toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Send' }))
  await waitFor(() => expect(screen.queryByText(/notes.txt/)).not.toBeInTheDocument())
  expect(sendMessage).toHaveBeenLastCalledWith(
    expect.objectContaining({ content: '', attachmentIds: ['uploaded-id'] }),
  )
  expect(vi.mocked(sendMessage).mock.calls[0]![0].nonce).toBe(
    vi.mocked(sendMessage).mock.calls[1]![0].nonce,
  )
})
it('shows one current expiry notice for staged files and drops it for Forever or the last removal', async () => {
  let period: Period | null = { value: 7, unit: 'days' }
  const reads = vi.fn(() => ({ period }))
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'upload_period' ? reads() : 'uploaded-id',
  )
  const notify = (serverId: string, kind: 'resynced' | 'uploadPeriodChanged') =>
    act(() => receiveChatEvent({ serverId, event: { kind }, occurredAtMs: 0 }))
  render(
    <Composer
      server="s"
      channel="dm"
      disabled={false}
      canAttach
      draftIdentity="expiry"
      target={null}
      cancel={() => {}}
      sent={() => {}}
    />,
  )
  expect(reads).not.toHaveBeenCalled()
  fireEvent.change(screen.getByLabelText('Attach files'), {
    target: { files: [file(), file('next.txt')] },
  })
  await screen.findByText('Files expire 7 days after upload.')
  expect(invokeBridge).toHaveBeenCalledWith('upload_period', { serverId: 's' })
  notify('other', 'uploadPeriodChanged')
  expect(reads).toHaveBeenCalledTimes(1)
  period = null
  notify('s', 'uploadPeriodChanged')
  await waitFor(() => expect(screen.queryByText(/Files expire/)).not.toBeInTheDocument())
  period = { value: 1, unit: 'months' }
  notify('s', 'resynced')
  const notice = 'Files expire 1 month after upload.'
  await screen.findByText(notice)
  const remove = screen.getByRole('button', { name: 'Remove', description: /notes.txt/ })
  fireEvent.click(remove)
  expect(screen.getByText(notice)).toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Remove' }))
  expect(screen.queryByText(notice)).not.toBeInTheDocument()
  notify('s', 'resynced')
  expect(reads).toHaveBeenCalledTimes(3)
})
it('rejects invalid files and enforces upload permission for paste/drop', () => {
  const { result } = renderHook(() => useUploads('limits', 's', 'c'))
  expect(() => result.current.add([new File([], 'empty')])).toThrow('1 byte')
  const large = file()
  Object.defineProperty(large, 'size', { value: MAX_FILE_BYTES + 1 })
  expect(() => result.current.add([large])).toThrow('25 MiB')
  expect(() => result.current.add(Array.from({ length: 11 }, () => file()))).toThrow('10 files')
  render(
    <Composer
      server="s"
      channel="c"
      disabled={false}
      target={null}
      cancel={() => {}}
      sent={() => {}}
    />,
  )
  expect(screen.getByRole('button', { name: 'Attach' })).toBeDisabled()
  fireEvent.paste(screen.getByRole('textbox'), { clipboardData: { files: [file()] } })
  // The composer reads the server's custom emoji for the : suggestions.
  expect(vi.mocked(invokeBridge).mock.calls.filter(([command]) => command !== 'get_emoji')).toEqual(
    [],
  )
})
it('cancels uploads, ignores late completion and allows failed transfers to retry', async () => {
  let finish!: (id: string) => void
  vi.mocked(invokeBridge).mockImplementation((command) =>
    command === 'attachment_transfer'
      ? new Promise((resolve) => {
          finish = resolve as (id: string) => void
        })
      : Promise.resolve(undefined),
  )
  const { result } = renderHook(() => useUploads('cancel', 's', 'c'))
  act(() => result.current.add([file()]))
  await waitFor(() => expect(result.current.items[0]?.status).toBe('uploading'))
  const key = result.current.items[0]!.key
  act(() => result.current.remove(key))
  await act(async () => finish('late-id'))
  expect(result.current.items).toHaveLength(0)
  expect(invokeBridge).toHaveBeenCalledWith('cancel_attachment', { transfer: key })
  vi.mocked(invokeBridge).mockRejectedValueOnce(new Error('Permission denied'))
  act(() => result.current.add([file()]))
  await waitFor(() => expect(result.current.items[0]?.error).toBe('Permission denied'))
  vi.mocked(invokeBridge).mockResolvedValue('retry-id')
  act(() => result.current.retry(result.current.items[0]!.key))
  await waitFor(() => expect(result.current.items[0]?.id).toBe('retry-id'))
})
it('retains ready attachments by draft identity across navigation', async () => {
  const first = renderHook(() => useUploads('draft-files', 's', 'c'))
  act(() => first.result.current.add([file()]))
  await waitFor(() => expect(first.result.current.items[0]?.status).toBe('ready'))
  first.unmount()
  const second = renderHook(() => useUploads('draft-files', 's', 'c'))
  expect(second.result.current.items[0]?.id).toBe('uploaded-id')
  const other = renderHook(() => useUploads('another-account', 's', 'c'))
  expect(other.result.current.items).toHaveLength(0)
})
it('loads media explicitly, revokes blob URLs, downloads natively and hides previews', async () => {
  const { revoke } = mockUrls()
  mockChannel()
  useDisplay.setState({ autoMedia: false })
  vi.mocked(invokeBridge).mockResolvedValue(btoa('image'))
  const props = {
    server: 's',
    conversation: 'channel',
    message: 'm',
    attachments: [{ id: 'a', filename: 'photo.png', mime: 'image/png', size: 1024 }],
    previews: [
      {
        url: 'https://example.com',
        title: 'Example card',
        description: 'Description',
        siteName: 'Example',
        imageUrl: null,
      },
    ],
  }
  const view = render(<MessageFiles {...props} />)
  expect(invokeBridge).not.toHaveBeenCalled()
  fireEvent.click(screen.getByRole('button', { name: 'Load image' }))
  await screen.findByAltText('photo.png')
  vi.mocked(invokeBridge).mockResolvedValue({
    id: 'receipt',
    filename: 'local-photo.png',
    canOpen: true,
  })
  fireEvent.click(screen.getByRole('button', { name: 'Download' }))
  await screen.findByText(/Saved photo.png/)
  fireEvent.click(screen.getByRole('button', { name: 'Open' }))
  expect(invokeBridge).toHaveBeenCalledWith('saved_attachment', { id: 'receipt', action: 'open' })
  vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'attachment_missing', message: 'Missing' })
  fireEvent.click(screen.getByRole('button', { name: 'Show in folder' }))
  await screen.findByText('Missing')
  expect(screen.getByRole('button', { name: 'Download' })).toBeEnabled()
  fireEvent.click(screen.getByRole('button', { name: 'Hide link preview' }))
  expect(screen.queryByText('Example card')).not.toBeInTheDocument()
  view.unmount()
  expect(revoke).toHaveBeenCalledWith('blob:test')
  render(<MessageFiles {...props} />)
  expect(screen.getByRole('button', { name: 'Show link preview' })).toBeInTheDocument()
  expect(mediaKind('image/svg+xml')).toBeNull()
  expect(mediaKind('text/html')).toBeNull()
  expect(fileSize(1024)).toBe('1.0 KiB')
})

function mockChannel() {
  vi.stubGlobal('__TAURI_INTERNALS__', { transformCallback: () => 42 })
}
function mockUrls() {
  const create = vi.fn(() => 'blob:test')
  const revoke = vi.fn()
  vi.stubGlobal(
    'URL',
    class extends URL {
      static createObjectURL = create
      static revokeObjectURL = revoke
    },
  )
  return { create, revoke }
}
function observeTiles() {
  const callbacks: ((visible: boolean) => void)[] = []
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(callback: (items: { isIntersecting: boolean }[]) => void) {
        callbacks.push((isIntersecting) => callback([{ isIntersecting }]))
      }
      observe() {}
      disconnect() {}
    },
  )
  return callbacks
}
const MiB = 1024 * 1024
const image = { id: 'sun', filename: 'Sun.jpg', mime: 'image/jpeg', size: 5 * MiB }
const movie = { id: 'take', filename: 'Take.mp4', mime: 'video/mp4', size: 10 * MiB }

it('renders retired uploads as named statuses without previews, playback or actions', () => {
  const tiles = observeTiles()
  render(
    <MessageFiles
      server="s"
      conversation="channel"
      message="retired"
      attachments={[
        { ...image, removal: 'removed' },
        { ...movie, removal: 'expired' },
      ]}
      previews={[]}
    />,
  )
  const card = screen.getByRole('group', { name: image.filename })
  expect(card).toHaveTextContent('Removed by an admin')
  expect(card.closest('[aria-live]')).toHaveAttribute('aria-live', 'polite')
  expect(screen.getByRole('group', { name: movie.filename })).toHaveTextContent('Expired')
  expect(screen.queryByText(/can’t play/)).not.toBeInTheDocument()
  expect(screen.queryByRole('button')).not.toBeInTheDocument()
  expect(tiles).toHaveLength(0)
  expect(invokeBridge).not.toHaveBeenCalled()
})

it('releases only the retired preview and stops its media even when another file remains', async () => {
  const { create, revoke } = mockUrls()
  create.mockReturnValueOnce('blob:movie').mockReturnValueOnce('blob:image')
  useDisplay.setState({ autoMedia: false })
  vi.mocked(invokeBridge).mockResolvedValue(btoa('preview'))
  const props = { server: 's', conversation: 'channel', message: 'mixed', previews: [] }
  const view = render(<MessageFiles {...props} attachments={[movie, image]} />)
  fireEvent.click(screen.getByRole('button', { name: 'Load video' }))
  const video = await screen.findByLabelText(movie.filename, { selector: 'video' })
  const pause = vi.fn()
  Object.defineProperties(video, { pause: { value: pause }, paused: { value: false } })
  fireEvent.click(screen.getByRole('button', { name: 'Load image' }))
  const thumbnail = await screen.findByAltText(image.filename)
  view.rerender(<MessageFiles {...props} attachments={[{ ...movie, removal: 'removed' }, image]} />)
  expect(pause).toHaveBeenCalledOnce()
  expect(video).not.toBeInTheDocument()
  expect(revoke).toHaveBeenCalledExactlyOnceWith('blob:movie')
  expect(screen.getByAltText(image.filename)).toBe(thumbnail)
  expect(invokeBridge).toHaveBeenCalledTimes(2)
})

it('limits automatic requests to recognized image and video types and inclusive byte caps', () => {
  expect(autoKind(image)).toBe('image')
  expect(autoKind(movie)).toBe('video')
  for (const file of [image, movie]) {
    expect(autoKind({ ...file, size: file.size + 1 })).toBeNull()
    expect(autoKind({ ...file, size: 0 })).toBeNull()
  }
  for (const mime of ['audio/mpeg', 'text/html', 'image/svg+xml', 'video/unknown']) {
    expect(autoKind({ ...image, mime })).toBeNull()
  }
})
it('cancels a retiring thumbnail without losing the adjacent image or accepting late data', async () => {
  const { create, revoke } = mockUrls()
  const tiles = observeTiles()
  const other = { ...image, id: 'tree', filename: 'Tree.jpg' }
  const props = { server: 's', conversation: 'channel', message: 'grid', previews: [] }
  let finish!: () => void
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    if (
      command === 'attachment_transfer' &&
      (args!.request as { attachment: string }).attachment === image.id
    )
      await new Promise<void>((resolve) => {
        finish = resolve
      })
    return btoa('preview')
  })
  const view = render(<MessageFiles {...props} attachments={[image, other]} />)
  act(() => tiles.forEach((show) => show(true)))
  const thumbnail = await screen.findByAltText(other.filename)
  view.rerender(<MessageFiles {...props} attachments={[{ ...image, removal: 'expired' }, other]} />)
  expect(invokeBridge).toHaveBeenLastCalledWith('cancel_attachment', {
    transfer: expect.any(String),
  })
  await act(async () => finish())
  expect(create).toHaveBeenCalledOnce()
  expect(revoke).not.toHaveBeenCalled()
  expect(screen.getByAltText(other.filename)).toBe(thumbnail)
  expect(screen.queryByAltText(image.filename)).not.toBeInTheDocument()
})
it('starts visible previews in a bounded queue and drops queued work when a tile leaves view', async () => {
  const { create, revoke } = mockUrls()
  const tiles = observeTiles()
  const files = Array.from({ length: 5 }, (_, index) => ({ ...image, id: String(index) }))
  const finish: (() => void)[] = []
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'attachment_transfer')
      await new Promise<void>((resolve) => finish.push(resolve))
    return btoa('image')
  })
  const view = render(
    <MessageFiles
      server="s"
      conversation="channel"
      message="m"
      attachments={files}
      previews={[]}
    />,
  )
  expect(invokeBridge).not.toHaveBeenCalled()
  expect(tiles).toHaveLength(5)
  act(() => tiles.forEach((show) => show(true)))
  expect(finish).toHaveLength(3)
  act(() => tiles[3]!(false))
  await act(async () => finish[0]!())
  expect(finish).toHaveLength(4)
  expect(invokeBridge).toHaveBeenLastCalledWith('attachment_transfer', {
    request: expect.objectContaining({ attachment: '4', autoPreview: 'image' }),
  })
  view.unmount()
  expect(
    vi.mocked(invokeBridge).mock.calls.filter(([c]) => c === 'cancel_attachment'),
  ).toHaveLength(3)
  await act(async () => finish.slice(1).forEach((resolve) => resolve()))
  expect(create).toHaveBeenCalledTimes(1)
  expect(revoke).toHaveBeenCalledWith('blob:test')
})

it('loads visible link images via the server independently of attachment preferences', async () => {
  mockUrls()
  const tiles = observeTiles()
  const audio = { id: 'track', filename: 'Track.mp3', size: MiB, mime: 'audio/mpeg' }
  const link = {
    url: 'https://example.org',
    imageUrl: 'https://example.org/thumb.png',
    title: 'Post',
    description: null,
    siteName: null,
  }
  render(
    <MessageFiles
      server="s"
      conversation="channel"
      message="manual"
      attachments={[audio, movie]}
      previews={[link]}
    />,
  )
  expect(tiles).toHaveLength(2)
  act(() => useDisplay.setState({ autoMedia: false }))
  act(() => tiles[0]!(true))
  expect(invokeBridge).not.toHaveBeenCalled()
  expect(screen.getByRole('button', { name: 'Load video' })).toBeEnabled()
  expect(screen.getByRole('button', { name: 'Load audio' })).toBeEnabled()
  vi.mocked(invokeBridge)
    .mockRejectedValueOnce(new Error('Unavailable'))
    .mockResolvedValue(JSON.stringify({ mime: 'image/png', data: btoa('thumb') }))
  act(() => tiles[1]!(true))
  fireEvent.click(await screen.findByRole('button', { name: 'Try again' }))
  await screen.findByAltText('Post')
  expect(invokeBridge).toHaveBeenCalledWith('attachment_transfer', {
    request: expect.objectContaining({
      preview: { message: 'manual', url: link.url, alone: true, size: 'medium' },
      server: 's',
    }),
  })
  expect(JSON.stringify(vi.mocked(invokeBridge).mock.calls)).not.toContain(link.imageUrl)
  act(() => useDisplay.setState({ linkPreviews: false }))
  expect(screen.queryByLabelText('Link preview')).not.toBeInTheDocument()
})

it('never requests hidden previews and discards a response after Privacy changes', async () => {
  const { create } = mockUrls()
  useDisplay.setState({ linkPreviews: false })
  const tiles = observeTiles()
  let finish!: (v: string) => void
  vi.mocked(invokeBridge).mockImplementation(
    () =>
      new Promise<string>((resolve) => {
        finish = resolve
      }),
  )
  render(
    <MessageFiles
      server="s"
      conversation="dm"
      message="test"
      attachments={[]}
      previews={[
        {
          url: 'https://example.org',
          imageUrl: 'https://example.org/thumb.jpg',
          title: 'Link',
          description: null,
          siteName: null,
        },
      ]}
    />,
  )
  expect(tiles).toHaveLength(0)
  act(() => useDisplay.setState({ linkPreviews: true }))
  act(() => tiles[0]!(true))
  const complete = finish
  act(() => useDisplay.setState({ linkPreviews: false }))
  expect(invokeBridge).toHaveBeenLastCalledWith('cancel_attachment', expect.anything())
  await act(async () => complete(JSON.stringify({ mime: 'image/jpeg', data: btoa('thumb') })))
  expect(create).not.toHaveBeenCalled()
})

it('keeps downloads across virtual row unmount and accepts native completion racing cancel', async () => {
  mockChannel()
  const file = { id: 'notes', filename: 'notes.zip', mime: 'application/zip', size: 100 }
  const row = (
    <MessageFiles
      server="s"
      conversation="channel"
      message="zip"
      attachments={[file]}
      previews={[]}
    />
  )
  let finish!: () => void
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    if (command === 'attachment_transfer') {
      const request = args!.request as { progress: { onmessage: (bytes: number) => void } }
      request.progress.onmessage(58)
      await new Promise<void>((resolve) => {
        finish = resolve
      })
      return { id: 'local-copy', filename: 'notes.zip', canOpen: false }
    }
  })
  const view = render(row)
  fireEvent.click(screen.getByRole('button', { name: 'Download' }))
  view.unmount()
  const resumed = render(row)
  expect(screen.getByRole('progressbar', { name: 'Downloading notes.zip' })).toHaveValue(58)
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
  expect(invokeBridge).toHaveBeenLastCalledWith('cancel_attachment', {
    transfer: expect.any(String),
  })
  await act(async () => finish())
  expect(screen.getByRole('button', { name: 'Show in folder' })).toBeEnabled()
  expect(screen.queryByRole('button', { name: 'Open' })).not.toBeInTheDocument()
  expect(screen.queryByRole('progressbar')).not.toBeInTheDocument()
  resumed.rerender(
    <MessageFiles
      server="s"
      conversation="other account"
      message="zip"
      attachments={[file]}
      previews={[]}
    />,
  )
  expect(screen.getByRole('button', { name: 'Download' })).toBeEnabled()
  expect(screen.queryByRole('button', { name: 'Show in folder' })).not.toBeInTheDocument()
})
