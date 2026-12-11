// Reactions (#79) through the shell. Counters arrive on `BridgeMessage`, and
// the server's events reach the conversation as `messagesChanged`. A
// rejected command carries a `ReactionError` whose `code` says why.
import { invokeBridge } from '../../lib/tauri'
import type { ReactionError } from '../../lib/generated/ReactionError'
import type { ReactionLimitsView } from '../../lib/generated/ReactionLimitsView'
import type { ReactionPageView } from '../../lib/generated/ReactionPageView'
import type { SetReactionLimitsInput } from '../../lib/generated/SetReactionLimitsInput'

export type { ReactionError, ReactionLimitsView, ReactionPageView, SetReactionLimitsInput }

/** Add (`add`) or remove this member's reaction with `emoji`, a Unicode emoji or `:name:`. */
export const react = (serverId: string, messageId: string, emoji: string, add: boolean) =>
  invokeBridge<void>('react', { input: { serverId, messageId, emoji, add } })

/** One page of who reacted with `emoji`, oldest first. */
export const listReactions = (
  serverId: string,
  messageId: string,
  emoji: string,
  options: { cursor?: string; limit?: number } = {},
) =>
  invokeBridge<ReactionPageView>('list_reactions', {
    input: { serverId, messageId, emoji, ...options },
  })

export const getReactionLimits = (serverId: string) =>
  invokeBridge<ReactionLimitsView>('get_reaction_limits', { serverId })

export const setReactionLimits = (input: SetReactionLimitsInput) =>
  invokeBridge<ReactionLimitsView>('set_reaction_limits', { input })

/** The `ReactionError` a command rejected with, if it is one. */
export function reactionError(error: unknown): Partial<ReactionError> | undefined {
  return error && typeof error === 'object' && 'code' in error
    ? (error as Partial<ReactionError>)
    : undefined
}
