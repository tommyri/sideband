import { useSyncExternalStore } from 'react'
import type { BridgePreview } from '../../lib/generated/BridgePreview'
import { useDisplay } from '../display/preferences'
import { cardFace, messageCards } from './link-model'

/** The message a card belongs to. */
type Place = { server: string; conversation: string; message: string }

// Cards the reader hid, until the app closes. The message and its cards both
// follow it, because a link is written out while its card is hidden.
let hidden: ReadonlySet<string> = new Set()
const listeners = new Set<() => void>()
const subscribe = (update: () => void) => {
  listeners.add(update)
  return () => listeners.delete(update)
}
const current = () => hidden
export const useHiddenCards = () => useSyncExternalStore(subscribe, current)
export function hideCard(identity: string, hide: boolean) {
  const next = new Set(hidden)
  if (hide) next.add(identity)
  else next.delete(identity)
  hidden = next
  for (const update of listeners) update()
}
export const cardIdentity = (
  { server, conversation, message }: Place,
  { preview, invite }: ReturnType<typeof messageCards>[number],
  index: number,
) => JSON.stringify([server, conversation, message, invite ? index : preview.url])

/** The links of a message that a card stands in for, with a space between them. */
export function useCardedLinks(
  place: Place,
  content: string,
  previews: readonly BridgePreview[],
): string {
  const enabled = useDisplay((s) => s.linkPreviews)
  const hidden = useHiddenCards()
  if (!enabled || (!previews.length && !/\/join/.test(content))) return ''
  return messageCards(content, [...previews])
    .filter(
      (card, i) =>
        !hidden.has(cardIdentity(place, card, i)) &&
        cardFace(card.preview, card.href, !!card.invite, false),
    )
    .map(({ preview }) => preview.url)
    .join(' ')
}
