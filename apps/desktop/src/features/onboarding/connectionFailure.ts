import type { BuildIdentity } from '../testing/api'
import { accessFailure, recoveryIntent } from './joinFlow'

export const steps = {
  find: 'Find server',
  join: 'Join with profile',
  saved: 'Reconnect to saved server',
  startup: 'Automatic startup',
}

export type Step = keyof typeof steps
export type Reason = keyof typeof explanations

// Never infer a network cause from a message. Leave validation, account and
// local profile problems with their own recovery actions.
export function connectionReason(code?: string): Reason | undefined {
  if (code && Object.hasOwn(explanations, code)) return code as Reason
  if (
    accessFailure(code) ||
    recoveryIntent(code) ||
    code === 'disconnected' ||
    code === 'invalid_server' ||
    code === 'pin_store' ||
    code === 'untrusted_certificate' ||
    /^server_[1-8]$/.test(code ?? '')
  )
    return undefined
  return 'unknown'
}

const explanations = {
  address_lookup: {
    summary: 'The server address couldn’t be looked up.',
    title: 'We couldn’t find this address',
    hint: 'Check the spelling and your internet connection. If the address looks right, check it with your host.',
  },
  timeout: {
    summary: 'The connection timed out.',
    title: 'The server took too long to respond',
    hint: 'Check your connection and try again. If you’re still waiting, ask your host if the server is available.',
  },
  server_details: {
    summary: 'The server answered, but its details didn’t load.',
    title: 'We couldn’t load the server details',
    hint: 'The server answered. Try again, then ask your host to check that the web service is running.',
  },
  invalid_details: {
    summary: 'The server returned unreadable details.',
    title: 'We couldn’t read the server details',
    hint: 'Ask your host to check the server setup and confirm which version of Sideband to use.',
  },
  server_9: {
    summary: 'The app and server use incompatible protocols.',
    title: 'You need a matching build',
    hint: 'Ask your host which build to install.',
  },
  connection_lost: {
    summary: 'The connection was lost during sign-in.',
    title: 'We lost the connection while joining',
    hint: 'Your profile is ready. Try again with the same username.',
  },
  unknown: {
    summary: 'The connection failed. Cause unknown.',
    title: 'We couldn’t connect',
    hint: 'Try again. If this keeps happening, share a short summary with your host so they can investigate.',
  },
}

export function explanation(step: Step, reason: Reason, revision: string) {
  const info = explanations[reason]
  if (reason === 'server_9') {
    const build = revision ? ' Your build is ' + revision + '.' : ''
    return {
      ...info,
      hint:
        info.hint + build + (step === 'find' ? ' Open the invitation again after installing.' : ''),
    }
  }
  if (step === 'saved' && reason === 'timeout')
    return {
      ...info,
      title: 'We couldn’t reconnect in time',
      hint: 'Check your connection and try again. If that doesn’t work, ask your host if the server is available.',
    }
  if (step === 'startup' && (reason === 'timeout' || reason === 'unknown'))
    return {
      ...info,
      title: 'We couldn’t connect at startup',
      hint: 'Try again or ask your host for help. Sideband will keep your usual server and profile.',
    }
  if (reason === 'connection_lost' && step !== 'join')
    return {
      ...info,
      title: 'We lost the connection',
      hint: 'Check your connection and try again.',
      summary: step === 'find' ? 'The connection was lost.' : info.summary,
    }
  return info
}

// A summary is generated from fixed phrases and validated build fields, never
// from an error object, a rendering of the surrounding UI or diagnostic logs.
export function safeBuild(build?: BuildIdentity | null) {
  const version =
    typeof build?.version === 'string' &&
    /^\d{1,4}\.\d{1,4}\.\d{1,4}(?:-(?:alpha|beta|rc)\.\d{1,5})?$/.test(build.version)
      ? build.version
      : 'Unknown version'
  const revision =
    typeof build?.commit === 'string' && /^[a-f\d]{7,40}$/i.test(build.commit)
      ? build.commit.slice(0, 7)
      : ''
  const platform = typeof build?.target === 'string' ? build.target : navigator.platform
  const os = /apple-darwin|^Mac/.test(platform)
    ? 'macOS'
    : /-windows-|^Win/.test(platform)
      ? 'Windows'
      : /linux/i.test(platform)
        ? 'Linux'
        : 'Unknown OS'
  const line = ['Sideband ' + version, revision || 'Unknown revision', os].join('  ·  ')
  return { line, revision, shortcut: os === 'macOS' ? 'Command+C' : 'Ctrl+C' }
}
