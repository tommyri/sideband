import type { ComponentProps } from 'react'
import type { BridgePreview } from '../../lib/generated/BridgePreview'
import { RichMessage } from './RichMessage'
import { useCardedLinks } from './link-visibility'

/** The text of a sent message, without the links that have a card below it. */
export function MessageText({
  place,
  previews,
  ...text
}: {
  place: Parameters<typeof useCardedLinks>[0]
  previews: readonly BridgePreview[]
} & Omit<ComponentProps<typeof RichMessage>, 'carded'>) {
  return <RichMessage {...text} carded={useCardedLinks(place, text.content, previews)} />
}
