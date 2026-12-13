// Reactions (#79): the counters as drawn from the server's summaries and this
// member's pending changes, and the words the counters, the who-reacted
// popover, the full list and the toast use. Pure, so the components and
// their tests share it.
import type { BridgeReaction } from '../../lib/generated/BridgeReaction'
import type { ReactionError } from '../../lib/generated/ReactionError'
import { catalog } from '../chat/rich-model'

/** U+FE0F, which the server ignores when it compares Unicode emoji. */
const PRESENTATION = /️/g

/** Normalize only Unicode. A custom group always has a supplied ID. */
export function reactionKey(text: string): string {
  return text.replace(PRESENTATION, '')
}

/** The name of a `:name:` text, or null for a Unicode emoji. */
export function customName(text: string): string | null {
  const match = /^:([^:]+):$/.exec(text)
  return match ? match[1]! : null
}

/** Keep display text separate from the exact identity used by commands. */
export function targetOf(counter: Counter) {
  return counter.custom ? counter.key : counter.emoji
}

/** A retired upload never inherits the artwork of its replacement. */
export function reactionImage(counter: Counter, catalog: import('../emoji/useEmojiSet').EmojiSet) {
  return counter.key.startsWith('c:') ? catalog.byId.get(counter.key.slice(2)) : undefined
}

export function isRemoved(counter: Counter, catalog: import('../emoji/useEmojiSet').EmojiSet) {
  return (
    counter.key.startsWith('l:') ||
    (!!counter.custom && catalog.current && !reactionImage(counter, catalog))
  )
}

/** This member's wanted state for one emoji, while it is being sent. */
export type Pending = { emoji: string; want: boolean }

/** A counter as drawn: the server's summary with this member's change applied. */
export type Counter = BridgeReaction & { me: boolean }

/**
 * The counters to draw: the server's, in its order, with each pending change
 * applied as wanted. The count moves by the difference between what this
 * member wants and what the server holds, so it is right whether the
 * server's event arrives before or after the reply. A new emoji goes last;
 * a count of 0 hides the counter.
 */
export function counters(
  reactions: readonly BridgeReaction[] | undefined,
  pending: ReadonlyMap<string, Pending> | undefined,
): Counter[] {
  // One counter per key and none at 0, whatever arrives (the shell does the
  // same): two with one key are added together under the first one's text.
  const list: Counter[] = []
  for (const r of reactions ?? []) {
    if (r.count <= 0) continue
    const held = list.find((counter) => counter.key === r.key)
    if (held) {
      held.count += r.count
      held.me ||= !!r.me
    } else list.push({ ...r, me: !!r.me })
  }
  if (!pending?.size) return list
  const shown = list.map((counter) => {
    const change = pending.get(counter.key)
    if (!change || change.want === counter.me) return counter
    return { ...counter, me: change.want, count: counter.count + (change.want ? 1 : -1) }
  })
  for (const [key, change] of pending) {
    if (!change.want || list.some((counter) => counter.key === key)) continue
    const custom = customName(change.emoji)
    shown.push({ emoji: change.emoji, key, custom: custom !== null, count: 1, me: true })
  }
  return shown.filter((counter) => counter.count > 0)
}

const TONES = ['light', 'medium-light', 'medium', 'medium-dark', 'dark']
const spoken = new Map<string, string>()
for (const entry of catalog.emoji) {
  const words = entry.spoken
  spoken.set(reactionKey(entry.emoji), words)
  // Five tones for one person; 25 for two, by the first person's tone and
  // then the second's.
  const skins = entry.skins ?? []
  skins.forEach((skin, index) => {
    const [first, second] =
      skins.length === 25 ? [TONES[Math.floor(index / 5)], TONES[index % 5]] : [TONES[index]]
    const tone =
      second === undefined || second === first
        ? `${first} skin tone`
        : `${first} and ${second} skin tones`
    spoken.set(reactionKey(skin), `${words}, ${tone}`)
  })
}

/** The emoji's spoken name: Unicode's name for a standard one (“thumbs up”), `:name:` for a custom one. */
export function spokenEmoji(text: string): string {
  return customName(text) !== null ? text : (spoken.get(reactionKey(text)) ?? text)
}

const plural = (count: number) => (count === 1 ? '1 reaction' : `${count} reactions`)

/**
 * A counter's accessible name: “fire, 4 reactions, including yours”, or
 * “:old_logo:, 2 reactions, removed emoji”.
 */
export function counterLabel(counter: Counter, removed: boolean): string {
  return [
    spokenEmoji(counter.emoji),
    plural(counter.count),
    counter.me && 'including yours',
    removed && 'removed emoji',
  ]
    .filter(Boolean)
    .join(', ')
}

/** “A”, “A and B”, “A, B and C”. */
export function listNames(names: readonly string[]): string {
  if (names.length <= 1) return names[0] ?? ''
  return `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`
}

export type Reactor = { name: string; you?: boolean; left?: boolean }

/** How a reactor is named: “you”, or “Riley (left Night Shift)”. */
export function reactorName(reactor: Reactor, serverName: string, you = 'you'): string {
  if (reactor.you) return you
  return reactor.left ? `${reactor.name} (left ${serverName})` : reactor.name
}

/**
 * The popover's sentence, in parts so “and 14 others” can be a link:
 * “Mina, Owen and you reacted with :tapeloop:”, or “Mina, …, Theo and 14
 * others reacted with 🎉”. You go last among the names shown, as drawn.
 */
export function whoReacted(
  reactors: readonly Reactor[],
  count: number,
  emoji: string,
  serverName: string,
): { names: string; others: string | null; rest: string } {
  const ordered = [...reactors.filter((r) => !r.you), ...reactors.filter((r) => r.you)]
  const names = ordered.map((r) => reactorName(r, serverName))
  const others = Math.max(0, count - names.length)
  const rest = ` reacted with ${emoji}`
  if (!others) return { names: listNames(names), others: null, rest }
  return {
    names: `${names.join(', ')} `,
    others: `and ${others} ${others === 1 ? 'other' : 'others'}`,
    rest,
  }
}

/** The whole sentence, for the counter's description. */
export function whoReactedText(...args: Parameters<typeof whoReacted>): string {
  const { names, others, rest } = whoReacted(...args)
  return `${names}${others ?? ''}${rest}`
}

/** Where a conversation is named in copy: “#general”, or a DM's name. */
export type Place = { label: string }

/**
 * Why a reaction did not change, for the toast. The three drawn messages
 * are the two limits and the missing permission; the others follow them.
 */
export function toastText(
  error: Partial<ReactionError> | undefined,
  emoji: string,
  add: boolean,
  serverName: string,
  place: string,
): string {
  const lead = add ? `Couldn’t add ${emoji}.` : `Couldn’t remove ${emoji}.`
  switch (error?.code) {
    case 'message_limit':
      return error.limit
        ? `${lead} This message already has ${error.limit} different reactions, the most ${serverName} allows.`
        : `${lead} This message already has the most different reactions ${serverName} allows.`
    case 'member_limit':
      return error.limit
        ? `${lead} You’ve added ${error.limit} reactions to this message, the most one member can add.`
        : `${lead} You’ve added the most reactions one member can add to this message.`
    case 'forbidden':
      // Only adding needs Add reactions. Removing one's own reaction is
      // never refused for permissions (a message out of sight is “gone”),
      // so a removal refused this way gets the general words.
      if (add) return `${lead} You can’t add reactions in ${place} any more.`
      return `${lead} Try again.`
    case 'rate_limited':
      return `${lead} You’re reacting too quickly. Wait a moment and try again.`
    case 'disconnected':
      return `${lead} ${serverName} isn’t connected. Try again when it reconnects.`
    case 'message_gone':
      return `${lead} The message was deleted.`
    case 'emoji_removed':
      return `${lead} This custom emoji was removed from ${serverName}.`
    case 'timeout':
      return `${lead} ${serverName} didn’t answer in time.`
    default:
      return `${lead} Try again.`
  }
}
