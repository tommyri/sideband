import { create } from 'zustand'
import type { BridgeEmojiRef } from '../../lib/generated/BridgeEmojiRef'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'

// Unfinished edits, kept for the session under the same key as the draft of a
// new message (`draftKey`) but apart from it. `open` is the message being
// edited, as it was when the person chose Edit: the server refuses the save
// when the message has changed since. `texts` holds changed text by message,
// also for edits that were set aside, until it is saved or cancelled.
type EditText = { text: string; selections: BridgeEmojiRef[] }
type Edits = { open: BridgeMessage | null; texts: Record<string, EditText> }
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

export const useOpenEdit = (key: string) => useEdits((all) => all[key]?.open ?? null)
export const useEditText = (key: string, id: string | undefined) =>
  useEdits((all) => (id === undefined ? undefined : all[key]?.texts[id]))

/** Edits `message` as it is now, with any text already kept for it. */
export const openEdit = (key: string, message: BridgeMessage) =>
  change(key, (edits) => ({ ...edits, open: message }))
/** Leaves the open edit. Its text returns when the person edits that message again. */
export const setEditAside = (key: string) => change(key, (edits) => ({ ...edits, open: null }))
/** Forgets an edit that was saved, cancelled or whose message is gone. */
export const discardEdit = (key: string, id: string) =>
  change(key, ({ open, texts }) => ({
    open: open?.id === id ? null : open,
    texts: without(texts, id),
  }))
export const updateEdit = (key: string, message: BridgeMessage, edit: EditText) =>
  change(key, ({ open, texts }) => {
    const unchanged =
      edit.text === message.content &&
      JSON.stringify(edit.selections) === JSON.stringify(message.emojiRefs ?? [])
    return {
      open,
      texts: unchanged ? without(texts, message.id) : { ...texts, [message.id]: edit },
    }
  })
