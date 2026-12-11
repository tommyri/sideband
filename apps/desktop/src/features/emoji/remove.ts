// Removing a custom emoji (#78), from the picker's menu or the Manage emoji
// page. Each place has its own confirmation and error line.
import { removeEmoji, type EmojiError } from './api'

/**
 * Removes the emoji. One that someone else removed first is gone, as asked,
 * so `not_found` counts as removed; any other refusal rejects with the
 * shell's `EmojiError`. The set changes when its `ss://emoji` event arrives.
 */
export async function removeCustomEmoji(server: string, emojiId: string): Promise<void> {
  try {
    await removeEmoji(server, emojiId)
  } catch (error) {
    if ((error as Partial<EmojiError> | null)?.code !== 'not_found') throw error
  }
}
