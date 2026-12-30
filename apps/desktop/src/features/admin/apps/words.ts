// The words that say who can use an app.
import type { AppRole } from '../../../lib/generated/AppRole'
import type { AppSettingsView } from '../../../lib/generated/AppSettingsView'
import type { Choices, Roles } from '../../apps/api'

const list = new Intl.ListFormat('en')

export const rolesOf = (settings: AppSettingsView): Roles =>
  settings.everyone ? null : settings.roleIds

export const choicesOf = (settings: AppSettingsView): Choices => ({
  roles: rolesOf(settings),
  channel: settings.postChannel,
})
export const sameChoices = (a: Choices, b: Choices) =>
  a.channel === b.channel && sameRoles(a.roles, b.roles)

export const sameRoles = (a: Roles, b: Roles) =>
  a === null || b === null ? a === b : a.length === b.length && a.every((id) => b.includes(id))

/** Someone who can use it now can't afterwards. */
export const takesAway = (from: Roles, to: Roles) =>
  to !== null && (from === null || from.some((id) => !to.includes(id)))

export function whoCanUse(roles: Roles, known: AppRole[]): string {
  if (roles === null) return 'Everyone can use it'
  if (!roles.length) return 'Nobody can use it'
  const names = known.filter(({ id }) => roles.includes(id)).map(({ name }) => name)
  // Someone just made or deleted a role. The names come in a moment.
  if (names.length < roles.length) return 'Certain roles can use it'
  return `${list.format(names)} can use it`
}
