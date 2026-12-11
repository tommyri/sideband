// Skin tones (#99), shared by the picker and the composer's `:` suggestions.
// Only a type comes from the chat model, so the chat model can import this
// without a cycle through the picker's model.
import type { CatalogEmoji } from '../chat/rich-model'

/** 0 is no skin tone; 1 to 5 are light to dark, as in the catalog's `skins`. */
export type SkinTone = 0 | 1 | 2 | 3 | 4 | 5
export const skinToneNames = [
  'No skin tone',
  'Light',
  'Medium-light',
  'Medium',
  'Medium-dark',
  'Dark',
]

/** The emoji with `tone`; two-person emoji get the same tone for both. */
export function withTone(entry: CatalogEmoji, tone: SkinTone): string {
  if (!tone || !entry.skins) return entry.emoji
  return (
    (entry.skins.length === 25 ? entry.skins[(tone - 1) * 6] : entry.skins[tone - 1]) ?? entry.emoji
  )
}

/** What a screen reader hears after a toned emoji's name: “medium skin tone”. */
export const spokenTone = (tone: SkinTone) => `${skinToneNames[tone]!.toLowerCase()} skin tone`
