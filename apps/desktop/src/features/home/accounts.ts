import type { ServerSummary } from '../../lib/bindings'
import type { SavedMembership } from '../../lib/generated/SavedMembership'

export function account(server: ServerSummary) {
  const { memberships = [], defaultId, conflict, unavailable } = server.profileSelection ?? {}
  const single =
    memberships.length === 1 &&
    !conflict &&
    !unavailable &&
    (!defaultId || memberships[0]?.profileId === defaultId)
  const preferred = single ? memberships[0] : memberships.find((m) => m.profileId === defaultId)
  const current = memberships.find((m) => m.profileId === server.connectedProfileId)
  const prompt = conflict
    ? 'Resolve conflict'
    : unavailable || (defaultId && !preferred)
      ? 'Unavailable'
      : memberships.length
        ? 'Ask each time'
        : 'Sign-in options'
  return { memberships, preferred, current, single, prompt }
}

export function handle(member: SavedMembership) {
  return member.username ? '@' + member.username : member.name
}
