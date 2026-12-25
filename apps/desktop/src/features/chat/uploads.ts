import { create } from 'zustand'
import { onConversationChange } from '../../lib/view-revisions'
import { useAppStore } from '../../store/app-store'
import { visible } from '../channels/workspace'
import { useVoiceStore } from '../voice/store'
import { errorText } from './api'
import { cancelFile, errorCode, fileData, MAX_FILE_BYTES, transferFile } from './attachments'

export type Upload = {
  /** Names one attempt to upload the file, in the shell as well. */
  key: string
  /** Stays the same when the file is uploaded again. */
  source: string
  file: File
  status: 'reading' | 'uploading' | 'ready' | 'error'
  id?: string
  uploadedAt?: number
  /** Sent with a message that the server has not refused, so it may have it. */
  posted?: boolean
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
export const useBatches = create<Record<string, Batch>>(() => ({}))
/** How many message boxes show each conversation: the main pane and voice can both. */
const shown = new Map<string, number>()
/** The uploads being read or sent. The others that are `reading` wait for a turn. */
const running = new Set<string>()
/** Servers whose shell refused an upload before the window heard of the outage. */
const refusing = new Set<string>()

// Only a running upload costs memory: its bytes are read into the page and the
// shell. A `File` that waits or is done does not, so none is dropped to save it:
// the web view keeps its bytes on disk, also when they came from memory (measured
// with WebKit on macOS).
// The shell runs at most 10 transfers at once, including previews and downloads.
// A conversation on screen can still start when the others use their share.
const RUNNING = 5
const HIDDEN_RUNNING = 3
// A server deletes files that were not sent within an hour.
const UNSENT_MS = 55 * 60 * 1000
const INTERRUPTED = 'Upload interrupted. Retry to continue.'
const DISCONNECTED = 'You were disconnected.'

const pending = (item: Upload) => item.status === 'reading' || item.status === 'uploading'
const expired = (item: Upload) =>
  item.status === 'ready' && Date.now() - item.uploadedAt! >= UNSENT_MS
const batches = () => Object.entries(useBatches.getState())
const itemsOf = (key: string) => useBatches.getState()[key]?.items ?? noUploads
const statusOf = (server: string) =>
  useAppStore.getState().servers.find(({ id }) => id === server)?.status.kind
// The shell takes a new upload only while it is connected.
function connected(server: string) {
  const status = statusOf(server)
  return !refusing.has(server) && (!status || status === 'connected')
}

let stopWatching: (() => void) | undefined
function setItems(key: string, items: Upload[], created?: Batch) {
  const { [key]: before = created, ...rest } = useBatches.getState()
  if (!before) return
  const now = new Set(items.map((item) => item.key))
  const dropped = before.items.filter((item) => !now.has(item.key))
  useBatches.setState(items.length ? { ...rest, [key]: { ...before, items } } : rest, true)
  dropped.forEach(stop)
  if (Object.keys(useBatches.getState()).length) stopWatching ??= watch()
  else {
    stopWatching?.()
    stopWatching = undefined
    refusing.clear()
  }
  startNext()
}
const patchItems = (key: string, change: (item: Upload) => Upload) =>
  setItems(key, itemsOf(key).map(change))
function stop({ key }: Upload) {
  if (running.delete(key)) void cancelFile(key)
}

function startNext() {
  const start = (open: boolean) => {
    for (const [key, { server, items }] of batches()) {
      if (shown.has(key) !== open || !connected(server)) continue
      if (items.some((item) => running.has(item.key))) continue
      const next = items.find((item) => item.status === 'reading')
      if (next && running.size < (open ? RUNNING : HIDDEN_RUNNING)) void upload(key, next)
    }
  }
  start(true)
  start(false)
}

async function upload(batch: string, { key, file }: Upload) {
  running.add(key)
  // Does nothing once the file was removed or its upload stopped.
  const update = (patch: Partial<Upload>) => {
    if (running.has(key))
      patchItems(batch, (item) => (item.key === key ? { ...item, ...patch } : item))
  }
  const { server, channel, account } = useBatches.getState()[batch]!
  let { servers } = useAppStore.getState()
  try {
    const data = await fileData(file)
    // Without a connection it waits for its turn again.
    if (!running.has(key) || !connected(server)) return
    update({ status: 'uploading' })
    servers = useAppStore.getState().servers
    const id = await transferFile({
      transfer: key,
      server,
      account,
      channel,
      filename: file.name,
      data,
      save: false,
    })
    update({ status: 'ready', id, uploadedAt: Date.now() })
  } catch (e) {
    if (errorCode(e) === 'disconnected') {
      // Nothing was sent: the connection is gone, or is another account's. The
      // change of status can still be on its way here.
      if (servers === useAppStore.getState().servers) refusing.add(server)
      update({ status: 'reading' })
    } else update({ status: 'error', error: errorText(e) })
  } finally {
    running.delete(key)
    startNext()
  }
}

const attempt = (file: File, source: string): Upload => ({
  key: crypto.randomUUID(),
  source,
  file,
  status: 'reading',
})
const again = ({ file, source }: Upload) => attempt(file, source)

export function addUploads(key: string, server: string, channel: string, files: File[]) {
  const items = itemsOf(key)
  if (files.length + items.length > 10)
    throw new Error('You can attach up to 10 files per message.')
  if (files.some((f) => !f.size || f.size > MAX_FILE_BYTES))
    throw new Error('Files must be between 1 byte and 25 MiB.')
  const view = useVoiceStore.getState().views[server]
  setItems(key, [...items, ...files.map((file) => attempt(file, crypto.randomUUID()))], {
    server,
    channel,
    account: view?.ownUserId,
    direct: !!view?.directMessages.some((dm) => dm.id === channel),
    items: noUploads,
  })
}
export const removeUpload = (key: string, id: string) =>
  setItems(
    key,
    itemsOf(key).filter((item) => item.key !== id),
  )
export const clearUploads = (key: string) => setItems(key, noUploads)

export const retryUpload = (key: string, id: string) =>
  patchItems(key, (item) => (item.key === id && item.status === 'error' ? again(item) : item))

/** Tells that a message box shows the conversation, until the result is called. */
export function showUploads(key: string) {
  shown.set(key, (shown.get(key) ?? 0) + 1)
  // Have files that the server has deleted meanwhile ready again before Send.
  if (itemsOf(key).some((item) => expired(item) && !item.posted))
    patchItems(key, (item) => (expired(item) && !item.posted ? again(item) : item))
  else startNext()
  return () => {
    const left = shown.get(key)! - 1
    if (left) shown.set(key, left)
    else shown.delete(key)
  }
}

/**
 * Waits until every file of the conversation is uploaded. A disconnect ends the
 * wait: the files stay, but nothing is sent by itself after connecting again.
 */
async function allReady(key: string) {
  const { length } = itemsOf(key)
  const server = useBatches.getState()[key]?.server
  await new Promise<void>((resolve) => {
    const check = () => {
      if (itemsOf(key).some(pending) && !(server && statusOf(server) === 'disconnected')) return
      ends.forEach((end) => end())
      resolve()
    }
    const ends = [useBatches.subscribe(check), useAppStore.subscribe(check)]
    check()
  })
  const items = itemsOf(key)
  // These wait for the next connection, without a Retry.
  if (items.some(pending)) throw new Error(DISCONNECTED)
  const failed = items.find((item) => item.status === 'error')
  if (failed || items.length !== length || items.some(expired))
    throw new Error(failed?.error ?? INTERRUPTED)
}

/**
 * Sends the files with `post`, which gets their IDs. Files that the server has
 * deleted because they waited too long are uploaded again first.
 *
 * After a post whose answer was lost, only the server knows whether it has the
 * message. It recognizes a repeated post for a few minutes, and after that by
 * its files. So those are not replaced until it says that it does not have them.
 */
export async function sendUploads(key: string, post: (ids: string[]) => Promise<unknown>) {
  const send = async () => {
    const before = itemsOf(key)
    const mark = (posted?: boolean) =>
      patchItems(key, (item) =>
        before.some((i) => i.key === item.key) ? { ...item, posted } : item,
      )
    const unanswered = before.some((item) => item.posted)
    mark(true)
    try {
      await post(before.map((item) => item.id!))
    } catch (e) {
      // A refusal says nothing about an earlier post without an answer.
      if (!unanswered && String(errorCode(e)).startsWith('server_')) mark()
      throw e
    }
  }
  const items = itemsOf(key)
  if (items.some(expired) && !items.some((item) => item.posted)) {
    patchItems(key, (item) => (expired(item) ? again(item) : item))
    await allReady(key)
  }
  try {
    await send()
  } catch (e) {
    if (!items.length || errorText(e) !== 'unknown attachment') throw e
    patchItems(key, again)
    await allReady(key)
    await send()
  }
}

/** Follows the connection, and drops the files of a conversation that is out of reach. */
function checkAccess() {
  const { servers } = useAppStore.getState()
  const { views } = useVoiceStore.getState()
  for (const [key, { server, channel, account, direct, items }] of batches()) {
    const summary = servers.find(({ id }) => id === server)
    const view = views[server]
    const accounts = [summary?.stamp?.accountId, view?.ownUserId]
    if (!summary || (account && accounts.some((id) => id && id !== account))) clearUploads(key)
    // The session ended. Like the text, the files stay for the next one.
    else if (summary.status.kind === 'disconnected') hold(key)
    else if (summary.status.kind === 'connected') {
      // Older direct messages are listed only once their page was loaded.
      if (view && !visible(view, channel) && !(direct && view.moreDirectMessages)) clearUploads(key)
    } else if (
      !['connecting', 'reconnecting', 'restoring'].includes(summary.status.kind) &&
      items.some(pending)
    )
      interrupt(key)
  }
}
/** Stops the running upload, which waits for its turn again. */
function hold(key: string) {
  if (itemsOf(key).some((item) => running.has(item.key)))
    patchItems(key, (item) => (running.has(item.key) ? again(item) : item))
}
function interrupt(key: string) {
  const items = itemsOf(key)
  items.filter(pending).forEach(stop)
  setItems(
    key,
    items.map((item) => (pending(item) ? { ...item, status: 'error', error: INTERRUPTED } : item)),
  )
}
function watch() {
  const stops = [
    useAppStore.subscribe((next, before) => {
      if (next.servers === before.servers) return
      refusing.clear()
      checkAccess()
      startNext()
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
