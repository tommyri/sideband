import type { ApiError, ProbeInput } from '../../lib/bindings'

/** `ss_net::DEFAULT_PORT`: QUIC on UDP and HTTPS on TCP, as `ss-server init` writes. */
export const DEFAULT_PORT = 443

export class InvalidHttpsPort extends Error {
  constructor() {
    super('Enter an HTTPS port between 1 and 65535.')
  }
}
export function parseAddress(
  value: string,
  httpsPort?: string,
  defaultPort = DEFAULT_PORT,
): ProbeInput {
  const raw = value.trim().replace(/^ss:\/\//i, '')
  if (!raw || /[\s/@?#]/.test(raw) || raw.includes('://'))
    throw new Error('Enter a host, host:port, or ss://host:port.')
  const match = raw.match(/^(\[[a-f\d:]+\]|[^:]+)(?::(\d+))?$/i)
  if (!match || !match[1]) throw new Error('Use [IPv6]:port for an IPv6 address.')
  const port = match[2] ? Number(match[2]) : defaultPort
  const https = httpsPort ? Number(httpsPort) : port
  if (!Number.isInteger(port) || port < 1 || port > 65535)
    throw new Error('Ports must be between 1 and 65535.')
  if (httpsPort && (!/^\d+$/.test(httpsPort) || https < 1 || https > 65535))
    throw new InvalidHttpsPort()
  return { host: match[1].replace(/^\[|\]$/g, '').toLowerCase(), port, httpsPort: https }
}
export function profileNameIssue(value: string): string | undefined {
  const name = value.trim()
  if (!name || [...name].length > 64) return 'Choose a profile name between 1 and 64 characters.'
  if (/\p{Cc}/u.test(name)) return 'Remove control characters from your profile name.'
}

/**
 * What is wrong with a new username while it is still being typed.
 *
 * A name that is merely too short is left for submit, so the first keystroke
 * is not an error.
 */
export function usernameTypingIssue(username: string): string | undefined {
  const name = username.trim()
  const rejected = [...new Set(name.replace(/[a-z0-9_.]/g, ''))]
  if (rejected.length) {
    // One reason at a time, so the message stays short as the name is corrected.
    if (rejected.some((char) => /\p{Lu}/u.test(char)))
      return 'Use lowercase letters. Capital letters aren’t allowed.'
    if (rejected.some((char) => /\s/.test(char))) return 'Usernames can’t contain spaces.'
    const shown = rejected
      .slice(0, 3)
      .map((char) => `“${char}”`)
      .join(' ')
    return `${shown} can’t be used. Use lowercase letters, digits, underscores or dots.`
  }
  if (name.length > 32) return 'Use 32 characters or fewer.'
  return undefined
}
export type AccountField = 'username' | 'invite'
/** Problems with the username and invite code of a new member, by field. */
export function accountErrors(
  username: string,
  inviteRequired: boolean,
  invite: string,
  server?: string,
): Partial<Record<AccountField, string>> {
  const errors: Partial<Record<AccountField, string>> = {}
  if (!username.trim())
    errors.username = server ? `Enter your username on ${server}.` : 'Enter your username.'
  else if (!/^[a-z0-9_.]{3,32}$/.test(username.trim()))
    errors.username =
      usernameTypingIssue(username) ?? 'Use 3–32 lowercase letters, digits, underscores or dots.'
  if (inviteRequired && !invite.trim()) errors.invite = 'Enter the invite code from your host.'
  return errors
}
const errors: Record<string, string> = {
  server_1: 'Your profile or saved session was not accepted. Check with the server admin.',
  server_2: 'Registration is unavailable or this invite is not allowed. Ask the server owner.',
  server_3: 'That invite or account could not be found.',
  server_4: 'Check your username and invite code.',
  server_5: 'Too many attempts. Wait a moment before trying again.',
  server_6: 'That username is already taken. Choose another.',
  server_7: 'This account is banned from the server. Contact its owner.',
  server_8: 'The server encountered a problem. Try again later.',
  server_9: 'Ask the host for a matching build of Sideband.',
  invalid_server: 'Check the server address and ports, then try again.',
  pin_store:
    'Sideband couldn’t access the saved server identity. Check access to your local data and try again.',
  untrusted_certificate: 'This server needs verification before you can sign in.',
  timeout: 'The server did not respond in time. Check the address and network, then try again.',
  disconnected: 'No saved session is available. Connect again with your profile.',
}
export function friendlyError(caught: unknown): string {
  const error = caught as Partial<ApiError> | null
  return (
    (error?.code && errors[error.code]) || error?.message || 'Connection failed. Please try again.'
  )
}
export const groupedFingerprint = (value: string) =>
  value
    .replace(/:/g, '')
    .match(/.{1,4}/g)
    ?.join(' ') ?? value
