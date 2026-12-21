import { listen } from '@tauri-apps/api/event'
import { invokeBridge } from '../../lib/tauri'
import { readInvitation } from '../profile/pairing/api'
import { parseInvitationLink } from './invitation-link'

export type Invitation = ReturnType<typeof parseInvitationLink>
export type AppLink =
  | { kind: 'pair'; value: string }
  | { kind: 'invite'; value: string; invitation: Invitation }
  | { kind: 'invalid'; value: null }

function parseLink(value: string): AppLink | undefined {
  if (value.startsWith('sideband://pair?')) {
    try {
      readInvitation(value, '')
      return { kind: 'pair', value }
    } catch {
      return
    }
  }
  if (!/^sideband:\/\/join(?:[/?#]|$)/.test(value)) return
  try {
    // URI handlers can serialize an empty path as "/". Strip only that
    // root slash on launch, before strict validation and deduplication.
    const link = value.replace(/^sideband:\/\/join\/\?/, 'sideband://join?')
    return { kind: 'invite', value: link, invitation: parseInvitationLink(link) }
  } catch {
    return { kind: 'invalid', value: null }
  }
}

// Local chat invitations enter the same review queue as OS-delivered links.
const chatInvites = new Set<(link: AppLink) => void>()
export function reviewInvitation(value: string, invitation: Invitation) {
  for (const receive of chatInvites) receive({ kind: 'invite', value, invitation })
}

// Install the live listener first. A second launch can supersede the initial
// URL while the main window is still reading the saved server directory.
export async function listenForAppLinks(received: (link: AppLink) => void) {
  let delivered = false
  function deliver(url: string) {
    const link = parseLink(url)
    if (!link) return
    delivered = true
    received(link)
  }
  const stop = await listen<string[]>('deep-link://new-url', ({ payload }) => {
    for (const url of payload) deliver(url)
  }).catch(() => undefined)
  const initial = await invokeBridge<string | null>('current_app_link').catch(() => null)
  if (initial && !delivered) deliver(initial)
  chatInvites.add(received)
  return () => {
    chatInvites.delete(received)
    stop?.()
  }
}
