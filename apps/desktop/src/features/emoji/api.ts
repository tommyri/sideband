// Custom emoji of a server (#78). Rust keeps each set in step with its
// server and on disk; images load from `src` and `stillSrc`, local
// `sideband-emoji:` addresses served from a disk cache. Use `stillSrc` while
// `prefers-reduced-motion: reduce` matches. A rejected command carries an
// `EmojiError`: show `message` next to `field` when one is set.
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { invokeBridge } from '../../lib/tauri'
import type { EmojiEvent } from '../../lib/generated/EmojiEvent'
import type { EmojiLimitsView } from '../../lib/generated/EmojiLimitsView'
import type { EmojiSetView } from '../../lib/generated/EmojiSetView'
import type { EmojiView } from '../../lib/generated/EmojiView'
import type { SetEmojiLimitsInput } from '../../lib/generated/SetEmojiLimitsInput'

export type { EmojiError } from '../../lib/generated/EmojiError'
export type { EmojiErrorCode } from '../../lib/generated/EmojiErrorCode'
export type { EmojiChangeView } from '../../lib/generated/EmojiChangeView'
export type { EmojiEvent, EmojiLimitsView, EmojiSetView, EmojiView }

/** The server's set: the connected client's, or the copy saved on disk. */
export const getEmoji = (serverId: string) => invokeBridge<EmojiSetView>('get_emoji', { serverId })

/** Upload an image (PNG, JPEG or GIF, base64) under `name`. */
export const addEmoji = (serverId: string, name: string, data: string) =>
  invokeBridge<EmojiView>('add_emoji', { input: { serverId, name, data } })

export const removeEmoji = (serverId: string, emojiId: string) =>
  invokeBridge<void>('remove_emoji', { serverId, emojiId })

export const setEmojiLimits = (input: SetEmojiLimitsInput) =>
  invokeBridge<EmojiLimitsView>('set_emoji_limits', { input })

/** Called when the shell has applied a change to the server's emoji set or limits. */
export const listenForEmoji = (changed: (event: EmojiEvent) => void): Promise<UnlistenFn> =>
  listen<EmojiEvent>('ss://emoji', ({ payload }) => changed(payload))
