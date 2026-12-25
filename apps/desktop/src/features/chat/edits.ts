import { create } from 'zustand'
import type { BridgeEmojiRef } from '../../lib/generated/BridgeEmojiRef'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
import { chatSnapshot } from './api'

// Unfinished edits, kept for the session under the same key as the draft of a
// new message (`draftKey`) but apart from it. `open` is the message being
// edited, as it was when the person chose Edit: the server refuses the save
// when the message has changed since. `texts` holds changed text by message,
// also for edits that were set aside, until it is saved or cancelled. `saved`
// is set once the open edit was saved but stayed open for newer text: `open`
// then has the saved text and still the `editedAt` from before.
type EditText = { text: string; selections: BridgeEmojiRef[] }
type Edits = { open: BridgeMessage | null; saved?: boolean; texts: Record<string, EditText> }
const none: Edits = { open: null, texts: {} }
const useEdits = create<Record<string, Edits>>(() => ({}))

function change(key: string, next: (edits: Edits) => Edits) {
  useEdits.setState((all) => {
    const edits = next(all[key] ?? none)
    const rest = { ...all }
    if (edits.open || Object.keys(edits.texts).length) rest[key] = edits
    else delete rest[key]
    return rest
  }, true)
}
function without(texts: Edits['texts'], id: string) {
  const rest = { ...texts }
  delete rest[id]
  return rest
}
const same = (a: EditText, b: EditText) =>
  a.text === b.text && JSON.stringify(a.selections) === JSON.stringify(b.selections)
const original = (message: BridgeMessage): EditText => ({
  text: message.content,
  selections: message.emojiRefs ?? [],
})

export const useOpenEdit = (key: string) => useEdits((all) => all[key]?.open ?? null)
export const useEditText = (key: string, id: string | undefined) =>
  useEdits((all) => (id === undefined ? undefined : all[key]?.texts[id]))

/** Edits `message` as it is now, with any text already kept for it. */
export const openEdit = (key: string, message: BridgeMessage) =>
  change(key, (edits) => ({ ...edits, open: message, saved: false }))
/** Leaves the open edit. Its text returns when the person edits that message again. */
export const setEditAside = (key: string) => change(key, (edits) => ({ ...edits, open: null }))
/** Forgets an edit that was saved, cancelled or whose message is gone. */
export const discardEdit = (key: string, id: string) =>
  change(key, (edits) => ({
    ...edits,
    ...(edits.open?.id === id && { open: null, saved: false }),
    texts: without(edits.texts, id),
  }))
export const updateEdit = (key: string, message: BridgeMessage, edit: EditText) =>
  change(key, (edits) => ({
    ...edits,
    texts: same(edit, original(message))
      ? without(edits.texts, message.id)
      : { ...edits.texts, [message.id]: edit },
  }))
/** Keeps text that was changed while `sent` was being saved, and leaves its
 * edit open. False when there is none, so that the edit can close. `composing`
 * says that an input method holds text the edit does not have yet. */
export function keepNewerEdit(key: string, id: string, sent: EditText, composing: boolean) {
  const { open, texts } = useEdits.getState()[key] ?? none
  const now = texts[id] ?? (open?.id === id ? original(open) : undefined)
  if (!now || (same(now, sent) && !composing)) return false
  change(key, (edits) => ({
    ...edits,
    ...(open?.id === id && {
      open: { ...open, content: sent.text, emojiRefs: sent.selections },
      saved: true,
    }),
    texts: same(now, sent) ? without(texts, id) : { ...texts, [id]: now },
  }))
  return true
}
/** The revision to save the open edit on. The answer to a save does not carry
 * the new one, so read it when that edit is saved again. A message that no
 * longer has the text saved here was changed elsewhere: the old revision then
 * makes the server refuse, instead of overwriting that change. */
export async function editRevision(key: string, server: string, message: BridgeMessage) {
  if (useEdits.getState()[key]?.saved) {
    const { messages } = await chatSnapshot(server, message.channelId, message.id)
    const current = messages.find((item) => item.id === message.id)
    // The server trims what it stores.
    if (current?.content === message.content.trim()) return current.editedAt ?? 0
  }
  return message.editedAt ?? 0
}
