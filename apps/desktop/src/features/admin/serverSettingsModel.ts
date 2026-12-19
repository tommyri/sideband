import type { ServerSettingsFields } from '../../lib/generated/ServerSettingsFields'
export function validServerSettings(fields: ServerSettingsFields) {
  if (!fields.name.trim() || [...fields.name.trim()].length > 100)
    return 'Name must be 1 to 100 characters.'
  if ([...fields.description].length > 2048) return 'Description must be at most 2048 characters.'
  if (!['invite', 'open', 'closed'].includes(fields.registrationMode))
    return 'Choose a registration mode.'
  return ''
}

export function accessConfirmation(initial: ServerSettingsFields, next: ServerSettingsFields) {
  if (initial.serverPasswordRequired && !next.serverPasswordRequired) {
    if (next.registrationMode === 'open')
      return {
        title: 'Remove the server password?',
        detail:
          'Anyone with the address will be able to join. Returning members will no longer need a password.',
        action: 'Remove password',
      }
    const closed = next.registrationMode === 'closed'
    return {
      title: closed ? 'Close registration?' : 'Switch to Invite only?',
      detail:
        (closed ? 'No new members can join.' : 'New members will need an invitation.') +
        ' The shared password will be removed. Existing members can return without it.',
      action: closed ? 'Close registration' : 'Use Invite only',
    }
  }
  if (initial.registrationMode !== 'open' && next.registrationMode === 'open') {
    return {
      title: 'Open ' + next.name.trim() + (next.serverPasswordRequired ? ' with a password?' : '?'),
      detail: next.serverPasswordRequired
        ? 'Anyone with the address and password will be able to join. Existing members will need the password when they reconnect.'
        : 'Anyone with the address can join without an invitation or server password. Existing members will stay connected.',
      action: 'Open registration',
    }
  }
  return null
}
