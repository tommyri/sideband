import { create } from 'zustand'
import { onConversationChange } from '../../lib/view-revisions'
import { useAppStore } from '../../store/app-store'
import { visible } from '../channels/workspace'
import { useVoiceStore } from '../voice/store'
import { errorText } from './api'
import { cancelFile, fileData, MAX_FILE_BYTES, transferFile } from './attachments'

export type Upload = {
  key: string
  file: File
  status: 'reading' | 'uploading' | 'ready' | 'error'
  id?: string
  uploadedAt?: number
  error?: string
}
// The unsent files of one conversation, kept for the session under the same key
// as its draft (`draftKey`). They belong to the conversation, not to its message
// box, so they keep uploading while another one is open. `account` and `direct`
// say how the member had access when they attached the first file.
type Batch = {
  server: string
  channel: string
  account?: string
  direct: boolean
  items: Upload[]
}
export const noUploads: Upload[] = []
// Batches nobody looks at are in the order they were left, oldest first.
export const useBatches = create<Record<string, Batch>>(() => ({}))
/** How many message boxes show each conversation: the main pane and voice can both. */
const shown = new Map<string, number>()
/** The uploads being read or sent. The others that are `reading` wait for a turn. */
const running = new Set<string>()

// The shell runs at most 10 transfers at once, including previews and downloads.
// A conversation on screen can still start when the others use their share.
const RUNNING = 5
const HIDDEN_RUNNING = 3
// What is kept of conversations nobody looks at. A server accepts 500 MiB from
// one member per day unless its operator changed that.
const HIDDEN_BYTES = 500 * 1024 * 1024
const HIDDEN_BATCHES = 20
// A server deletes files that were not sent within an hour.
const UNSENT_MS = 55 * 60 * 1000

const pending = (item: Upload) => item.status === 'reading' || item.status === 'uploading'
const batches = () => Object.entries(useBatches.getState())
const itemsOf = (key: string) => useBatches.getState()[key]?.items ?? noUploads

let stopWatching: (() => void) | undefined
function setItems(key: string, items: Upload[], created?: Batch) {
  const { [key]: before = created, ...rest } = useBatches.getState()
  if (!before) return
  const now = new Set(items.map((item) => item.key))
  const dropped = before.items.filter((item) => !now.has(item.key))
  // Replaced in place, so that the order in which batches were left stays.
  useBatches.setState(
    items.length ? { ...useBatches.getState(), [key]: { ...before, items } } : rest,
    true,
  )
  dropped.forEach(stop)
  if (Object.keys(useBatches.getState()).length) stopWatching ??= watch()
  else {
    stopWatching?.()
    stopWatching = undefined
  }
  startNext()
}
function stop({ key }: Upload) {
  if (running.delete(key)) void cancelFile(key)
}

function startNext() {
  const start = (open: boolean) => {
    for (const [key, { items }] of batches()) {
      if (shown.has(key) !== open || items.some((item) => running.has(item.key))) continue
      const next = items.find((item) => item.status === 'reading')
      if (next && running.size < (open ? RUNNING : HIDDEN_RUNNING)) void upload(key, next)
    }
  }
  start(true)
  start(false)
}

async function upload(batch: string, { key, file }: Upload) {
  running.add(key)
  // False once the file was removed or its upload stopped.
  const update = (patch: Partial<Upload>) => {
    if (!running.has(key)) return false
    setItems(
      batch,
      itemsOf(batch).map((item) => (item.key === key ? { ...item, ...patch } : item)),
    )
    return true
  }
  try {
    const data = await fileData(file)
    const target = useBatches.getState()[batch]
    if (!target || !update({ status: 'uploading' })) return
    const id = await transferFile({
      transfer: key,
      server: target.server,
      channel: target.channel,
      filename: file.name,
      data,
      save: false,
    })
    update({ status: 'ready', id, uploadedAt: Date.now() })
  } catch (e) {
    update({ status: 'error', error: errorText(e) })
  } finally {
    running.delete(key)
    startNext()
  }
}

export function addUploads(key: string, server: string, channel: string, files: File[]) {
  const items = itemsOf(key)
  if (files.length + items.length > 10)
    throw new Error('You can attach up to 10 files per message.')
  if (files.some((f) => !f.size || f.size > MAX_FILE_BYTES))
    throw new Error('Files must be between 1 byte and 25 MiB.')
  const view = useVoiceStore.getState().views[server]
  setItems(
    key,
    [
      ...items,
      ...files.map((file): Upload => ({ key: crypto.randomUUID(), file, status: 'reading' })),
    ],
    {
      server,
      channel,
      account: view?.ownUserId,
      direct: !!view?.directMessages.some((dm) => dm.id === channel),
      items: noUploads,
    },
  )
}
export const removeUpload = (key: string, id: string) =>
  setItems(
    key,
    itemsOf(key).filter((item) => item.key !== id),
  )
export const clearUploads = (key: string) => setItems(key, noUploads)

const again = ({ file }: Upload): Upload => ({ key: crypto.randomUUID(), file, status: 'reading' })
export const retryUpload = (key: string, id: string) =>
  setItems(
    key,
    itemsOf(key).map((item) => (item.key === id && item.status === 'error' ? again(item) : item)),
  )

/** Tells that a message box shows the conversation, until the result is called. */
export function showUploads(key: string) {
  shown.set(key, (shown.get(key) ?? 0) + 1)
  // The server has deleted files that waited too long, so send those once more.
  const expired = (item: Upload) =>
    item.status === 'ready' && Date.now() - item.uploadedAt! >= UNSENT_MS
  const items = itemsOf(key)
  if (items.some(expired))
    setItems(
      key,
      items.map((item) => (expired(item) ? again(item) : item)),
    )
  else startNext()
  return () => {
    const left = shown.get(key)! - 1
    if (left) return void shown.set(key, left)
    shown.delete(key)
    const { [key]: batch, ...rest } = useBatches.getState()
    if (batch) useBatches.setState({ ...rest, [key]: batch }, true)
    dropOldest()
  }
}

function dropOldest() {
  const hidden = batches().filter(([key]) => !shown.has(key))
  const sizes = hidden.map(([, { items }]) => items.reduce((sum, { file }) => sum + file.size, 0))
  let bytes = sizes.reduce((sum, size) => sum + size, 0)
  let count = hidden.length
  hidden.forEach(([key], index) => {
    if (count <= HIDDEN_BATCHES && bytes <= HIDDEN_BYTES) return
    clearUploads(key)
    count--
    bytes -= sizes[index]!
  })
}

/** Ends uploads whose session or access to the conversation has ended. */
function checkAccess() {
  const { servers } = useAppStore.getState()
  const { views } = useVoiceStore.getState()
  for (const [key, { server, channel, account, direct, items }] of batches()) {
    const summary = servers.find(({ id }) => id === server)
    const view = views[server]
    const accounts = [summary?.stamp?.accountId, view?.ownUserId]
    // `disconnected` is a session that ended: the member left it or was removed.
    if (
      !summary ||
      summary.status.kind === 'disconnected' ||
      (account && accounts.some((id) => id && id !== account))
    )
      clearUploads(key)
    else if (summary.status.kind === 'connected') {
      // Older direct messages are listed only once their page was loaded.
      if (view && !visible(view, channel) && !(direct && view.moreDirectMessages)) clearUploads(key)
    } else if (!['reconnecting', 'restoring'].includes(summary.status.kind) && items.some(pending))
      interrupt(key)
  }
}
function interrupt(key: string) {
  const items = itemsOf(key)
  items.filter(pending).forEach(stop)
  setItems(
    key,
    items.map((item) =>
      pending(item)
        ? { ...item, status: 'error', error: 'Upload interrupted. Retry to continue.' }
        : item,
    ),
  )
}
function watch() {
  const stops = [
    useAppStore.subscribe((next, before) => {
      if (next.servers !== before.servers) checkAccess()
    }),
    useVoiceStore.subscribe((next, before) => {
      if (next.views !== before.views) checkAccess()
    }),
    onConversationChange((server, channel, revoked) => {
      if (!revoked || !channel) return
      for (const [key, batch] of batches())
        if (batch.server === server && batch.channel === channel) clearUploads(key)
    }),
  ]
  return () => stops.forEach((end) => end())
}
