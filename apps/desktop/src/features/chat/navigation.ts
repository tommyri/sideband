import type { Gif } from './api'
import { create } from 'zustand'
import type { BridgeAbout } from '../../lib/generated/BridgeAbout'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
import { useAppStore } from '../../store/app-store'
import { useVoiceStore } from '../voice/store'
import { openAppChat } from '../apps/chats'
import { parseMessageLink } from './rich-model'
export const useChatNavigation = create<{
  request: { server: string; channel: string; message: string; sequence: number } | null
}>(() => ({ request: null }))
export function navigateMessage(value: string) {
  const target = parseMessageLink(value)
  if (!target) throw new Error('Invalid message link.')
  if (!useAppStore.getState().servers.some((s) => s.id === target.server))
    throw new Error('Connect to this message’s server first.')
  useAppStore.getState().selectServer(target.server)
  if (!openAppChat(target.server, target.channel))
    useVoiceStore.getState().select(target.server, target.channel, { message: true })
  useChatNavigation.setState((s) => ({
    request: { ...target, sequence: (s.request?.sequence ?? 0) + 1 },
  }))
}
// Session-only drafts, isolated by server, account and conversation. Nothing is
// written to disk; leaving a channel temporarily does not discard typed work.
export type ReplyDraft = Pick<BridgeMessage, 'id' | 'authorName' | 'content' | 'deleted'>
export function replyPreview(message: BridgeMessage): ReplyDraft {
  return {
    id: message.id,
    authorName: message.authorName,
    content:
      message.content.trim() || message.attachments[0]?.filename || (message.gifId ? 'GIF' : ''),
    deleted: message.deleted,
  }
}
type ChatDraft = {
  removedLinks?: string[]
  gif?: Gif | null
  selections?: BridgeMessage['emojiRefs']
  text: string
  reply: ReplyDraft | null
  /** What it is about, in the chat beside an app. */
  about?: BridgeAbout | null
  sending: boolean
}
const emptyDraft: ChatDraft = { text: '', reply: null, sending: false }
const useDrafts = create<Record<string, ChatDraft>>(() => ({}))

export const draftKey = (server: string, user: string, channel: string) =>
  JSON.stringify([server, user, channel])
export function useChatDraft<T>(key: string, select: (draft: ChatDraft) => T) {
  return useDrafts((drafts) => select(drafts[key] ?? emptyDraft))
}
export function readSelections(key: string) {
  return useDrafts.getState()[key]?.selections ?? []
}
export function readDraftText(key: string) {
  return useDrafts.getState()[key]?.text ?? ''
}
export function updateDraft(key: string, patch: Partial<ChatDraft>) {
  useDrafts.setState((drafts) => {
    const draft = { ...(drafts[key] ?? emptyDraft), ...patch }
    const next = { ...drafts }
    if (draft.gif || draft.text || draft.reply || draft.about || draft.sending) next[key] = draft
    else delete next[key]
    return next
  }, true)
}
export function markReplyUnavailable(key: string, id: string) {
  const reply = useDrafts.getState()[key]?.reply
  if (reply?.id === id && !reply.deleted)
    updateDraft(key, { reply: { id, deleted: true, content: '', authorName: null } })
}

const attempts = new Map<string, { identity: string; nonce: string }>()
export function draftNonce(key: string, identity: string) {
  if (attempts.get(key)?.identity !== identity)
    attempts.set(key, { identity, nonce: crypto.randomUUID() })
  return attempts.get(key)!.nonce
}
export function clearDraftNonce(key: string) {
  attempts.delete(key)
}

/** Puts the keyboard in the message box of the conversation shown in `chat`. */
export const focusComposer = (chat?: Element | null) =>
  chat?.querySelector<HTMLElement>('.chat-composer [aria-autocomplete="list"]')?.focus()
