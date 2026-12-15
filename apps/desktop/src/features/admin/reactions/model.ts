// The Reactions part of Server settings (#79): two per-message limits.
import type { ReactionLimitsValues } from '../../../lib/generated/ReactionLimitsValues'
import type { ReactionLimitsView } from '../../../lib/generated/ReactionLimitsView'
import type { SetReactionLimitsInput } from '../../../lib/generated/SetReactionLimitsInput'

export type ReactionLimitKey = keyof ReactionLimitsValues
export type Drafts = Partial<Record<ReactionLimitKey, string>>

/** The fields in page order, as drawn in “Reaction limits · Server settings”. */
export const reactionLimitFields = [
  { key: 'emojiPerMessage', label: 'Different emoji per message', unit: 'emoji' },
  { key: 'perMember', label: 'Reactions per member', unit: 'per message' },
] as const satisfies readonly { key: ReactionLimitKey; label: string; unit: string }[]

/** “1 to 100” */
export const limitRange = (ceiling: number) => `1 to ${ceiling}`

/** The whole number typed, ignoring spaces, or null. */
export function parseLimit(text: string): number | null {
  const trimmed = text.replace(/\s/g, '')
  if (!/^\d+$/.test(trimmed)) return null
  const value = Number(trimmed)
  return Number.isSafeInteger(value) ? value : null
}

/** What is wrong with `text` for a limit of at most `ceiling`, or ''. */
export function limitError(text: string, ceiling: number) {
  const value = parseLimit(text)
  return value === null || value < 1 || value > ceiling
    ? `Enter a number from 1 to ${ceiling}.`
    : ''
}

/** Patch only fields changed from the revision the admin edited. */
export function limitUpdate(
  serverId: string,
  base: ReactionLimitsView,
  drafts: Drafts,
): SetReactionLimitsInput | null {
  const changes: Partial<ReactionLimitsValues> = {}
  for (const { key } of reactionLimitFields) {
    const text = drafts[key]
    if (text === undefined) continue
    const value = parseLimit(text)
    if (value !== null && value !== base.limits[key]) changes[key] = value
  }
  if (!Object.keys(changes).length) return null
  return { serverId, expectedRevision: base.revision, ...changes }
}
