// Reactions in one conversation (#79): the counter row under each message,
// Add reaction from the message toolbar and menu, the full list, the toast
// when a change is refused (shown by the window's `ToastRegion`), and the
// announcement of this member's own changes. Everything is hidden when the server lacks `reactions`.
import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
import type { ChatSnapshot } from '../../lib/generated/ChatSnapshot'
import type { EmojiSet } from '../emoji/useEmojiSet'
import { AddReactionPicker } from './AddReactionPicker'
import { EveryoneDialog } from './EveryoneDialog'
import { counters, reactionKey, type Counter } from './model'
import { ReactionRow } from './ReactionRow'
import { useReactionChanges } from './useReactionChanges'
import './reactions.css'

type Picker = { message: string; opener: HTMLElement; align: 'start' | 'end' }
type Everyone = { message: string; key: string }

export function useChatReactions({
  server,
  serverName,
  place,
  view,
  messages,
  own,
  emoji,
  refresh,
}: {
  server: string
  serverName: string
  /** The conversation in copy: “#general”, or a DM's name. */
  place: string
  view: ChatSnapshot | undefined
  messages: readonly BridgeMessage[]
  own: string | null
  emoji: EmojiSet
  refresh: () => Promise<void>
}) {
  const enabled = !!view?.reactions
  const canReact = enabled && !!view?.canReact
  const { changes, change, settle, announcement } = useReactionChanges({
    server,
    serverName,
    place,
    refresh,
  })
  const [picker, setPicker] = useState<Picker | null>(null)
  const [everyone, setEveryone] = useState<Everyone | null>(null)
  const byId = useMemo(() => new Map(messages.map((m) => [m.id, m])), [messages])
  // Accepted changes give way once the snapshot shows them.
  useEffect(() => settle(messages), [messages, settle])
  // The picker or the full list of a message that left the conversation
  // (deleted, or out of the loaded run) closes, and does not come back.
  if (picker && (!canReact || !byId.has(picker.message))) setPicker(null)
  if (everyone && !byId.has(everyone.message)) setEveryone(null)
  const countersOf = useCallback(
    (message: BridgeMessage): Counter[] => counters(message.reactions, changes.get(message.id)),
    [changes],
  )
  const author = (message: BridgeMessage) =>
    message.authorId !== null && message.authorId === own
      ? null
      : message.authorName || message.username || 'Unknown author'

  const toggle = (message: BridgeMessage, counter: Counter) => {
    if (counter.me) change(message.id, counter.emoji, false, counter.key)
    else if (canReact) change(message.id, counter.emoji, true, counter.key)
  }
  const counterElement = (message: string, key: string) =>
    document.querySelector<HTMLElement>(
      `[data-message-id="${CSS.escape(message)}"] [data-reaction-key="${CSS.escape(key)}"]`,
    )

  const row = (message: BridgeMessage): ReactNode => {
    if (!enabled || message.deleted) return null
    const list = countersOf(message)
    if (!list.length) return null
    return (
      <ReactionRow
        server={server}
        serverName={serverName}
        message={message.id}
        revision={message.reactionsRevision ?? 0}
        counters={list}
        canReact={canReact}
        adding={picker?.message === message.id && picker.align === 'start'}
        place={place}
        emoji={emoji}
        onToggle={(counter) => toggle(message, counter)}
        onAdd={(opener) => setPicker({ message: message.id, opener, align: 'start' })}
        onShowAll={(counter) => setEveryone({ message: message.id, key: counter.key })}
      />
    )
  }

  const pickerMessage = picker ? byId.get(picker.message) : undefined
  const everyoneMessage = everyone ? byId.get(everyone.message) : undefined
  const layer = (
    <>
      {picker && pickerMessage && (
        <AddReactionPicker
          server={server}
          opener={picker.opener}
          align={picker.align}
          hint={
            author(pickerMessage) === null
              ? 'Choose an emoji to react to your message.'
              : `Choose an emoji to react to ${author(pickerMessage)}’s message.`
          }
          onChoose={(choice) => {
            const key = choice.kind === 'custom' ? 'c:' + choice.emoji.id : reactionKey(choice.text)
            // Choosing an emoji already added leaves it as it is.
            const held = countersOf(pickerMessage).find((c) => c.key === key)
            if (!held?.me) change(pickerMessage.id, choice.text, true, key)
            setPicker(null)
            if (picker.opener.isConnected) picker.opener.focus()
          }}
          onClose={(focus) => {
            setPicker(null)
            if (focus && picker.opener.isConnected) picker.opener.focus()
          }}
        />
      )}
      {everyone && everyoneMessage && (
        <EveryoneDialog
          server={server}
          serverName={serverName}
          message={everyoneMessage.id}
          subtitle={
            author(everyoneMessage) === null
              ? `Your message in ${place}`
              : `${author(everyoneMessage)}’s message in ${place}`
          }
          counters={countersOf(everyoneMessage)}
          revision={everyoneMessage.reactionsRevision ?? 0}
          emoji={emoji}
          onClose={() => setEveryone(null)}
          returnTo={() => counterElement(everyone.message, everyone.key)}
        />
      )}
      <span className="sr-only" role="status" aria-live="polite">
        {announcement}
      </span>
    </>
  )

  return {
    enabled,
    canReact,
    row,
    layer,
    /** The picker is open for `message`. */
    pickerOpen: (message: string) => picker?.message === message,
    /** Opens Add reaction under `opener`. */
    add: (message: string, opener: HTMLElement, align: 'start' | 'end' = 'end') =>
      setPicker({ message, opener, align }),
  }
}
