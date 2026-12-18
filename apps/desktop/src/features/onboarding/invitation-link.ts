import type { ProbeInput } from '../../lib/bindings'
import { DEFAULT_PORT, parseAddress } from './validation'

const INVALID = 'This link is incomplete or invalid. Ask your host for the full link.'
export const invitationInstruction = 'Open this link or paste the whole message into Sideband.'
export const askHost = 'Need the app? Ask me for the installer, then come back here.'
const installFirst = 'Need the app? Install it first, then return to this message.'
const dnsLabel = /^[a-z0-9_](?:[a-z0-9_-]{0,61}[a-z0-9_])?$/

function linkHost(host: string) {
  // A link has no free-form address field. Reject ambiguous IPv4 spellings,
  // URL delimiters and malformed IPv6 before showing the destination.
  try {
    if (host.includes(':') && /^[a-f\d:]+$/.test(host)) {
      return new URL(`https://[${host}]`).hostname
    }
    const name = host.replace(/\.$/, '')
    if (
      name.length <= 253 &&
      name.split('.').every((label) => dnsLabel.test(label)) &&
      new URL(`https://${host}`).hostname === host
    )
      return host
  } catch {
    // Never expose a URL parser error containing the original input.
  }
  throw new Error(INVALID)
}

// The caller supplies certificate evidence. A host name alone cannot prove
// ownership or resolve whether a domain points at a private network.
function domainName(host: string) {
  return (
    /^[a-z0-9.-]+\.[a-z][a-z0-9-]+$/.test(host) &&
    !/\.(?:localhost|local|localdomain|lan|internal|home|arpa|onion)$/.test(host)
  )
}

// Only release packaging supplies a website. Never construct a download URL
// using a host name, revision or other data from a server or pasted invitation.
function buildDownload() {
  const url: string | undefined = import.meta.env.VITE_SIDEBAND_INSTALL_URL
  if (!url) return
  try {
    const { hostname, pathname } = new URL(url)
    const revision = /^\/download\/([0-9a-f]{40})\/$/.exec(pathname)?.[1]
    if (
      url === `https://${hostname}${pathname}` &&
      hostname.length <= 253 &&
      domainName(hostname) &&
      hostname.split('.').every((label) => dnsLabel.test(label)) &&
      revision
    )
      return { url, revision }
  } catch {
    // An unconfigured or malformed build still supports a direct invitation.
  }
}

export function installationStep(link: string, revision: string | null) {
  if (!link.startsWith('sideband://')) return null
  const download = buildDownload()
  return download && download.revision === revision
    ? { instruction: installFirst, url: download.url }
    : { instruction: askHost, url: null }
}

function base64url(bytes: string) {
  return btoa(bytes).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '')
}

function binary(encoded: string) {
  return atob(encoded.replaceAll('-', '+').replaceAll('_', '/'))
}

function directFragment(code: string, identity: string) {
  if (identity === 'public') return 'p.' + code
  if (!/^[0-9a-f]{64}$/.test(identity)) throw new Error(INVALID)
  const fingerprint = identity.replace(/../g, (byte) => String.fromCharCode(parseInt(byte, 16)))
  return 's.' + base64url(binary(code) + fingerprint)
}

function readDirect(fragment: string) {
  if (fragment.startsWith('p.')) return { code: fragment.slice(2), identity: 'public' }
  if (!/^s\.[\w-]{64}$/.test(fragment)) throw new Error(INVALID)
  const bytes = binary(fragment.slice(2))
  const code = base64url(bytes.slice(0, 16))
  const identity = Array.from(bytes.slice(16), (byte) =>
    byte.charCodeAt(0).toString(16).padStart(2, '0'),
  ).join('')
  return { code, identity }
}

export function invitationAddress({ host, port }: ProbeInput) {
  return linkHost(host.toLowerCase()) + (port === DEFAULT_PORT ? '' : `:${port}`)
}

function encode(target: ProbeInput, code: string, identity: string, web: boolean) {
  // ss-server's invite_code is 16 bytes. Only two bits of the final base64url digit are used.
  if (!/^[\w-]{21}[AQgw]$/.test(code)) throw new Error(INVALID)
  const { host, port, httpsPort } = target
  const address = invitationAddress(target)
  parseAddress(address, String(httpsPort))
  const fields = { address, httpsPort: httpsPort === port ? '' : String(httpsPort), code, identity }
  if (web && identity === 'public' && domainName(host)) {
    const authority = host + (httpsPort === 443 ? '' : `:${httpsPort}`)
    const fragment = port === httpsPort ? code : `${port}:${code}`
    return { link: `https://${authority}/join#${fragment}`, fields }
  }
  const link = new URL('sideband://join')
  link.searchParams.set('address', address)
  if (fields.httpsPort) link.searchParams.set('https', fields.httpsPort)
  link.hash = directFragment(code, identity)
  return { link: link.toString(), fields }
}

/** Only pass an independently verified public certificate endpoint. */
export function invitationLink(
  target: ProbeInput,
  code: string,
  identity: string,
  verifiedPublicEndpoint?: ProbeInput,
) {
  const verified =
    verifiedPublicEndpoint?.host === target.host &&
    verifiedPublicEndpoint.port === target.port &&
    verifiedPublicEndpoint.httpsPort === target.httpsPort
  return encode(target, code, identity, verified).link
}

function decode(link: URL) {
  const fragment = link.hash.slice(1)
  if (link.protocol === 'https:') {
    // The HTTPS origin alone supplies the host. No redirect or alternate
    // host from the fragment, query or page content can become a target.
    const httpsPort = Number(link.port || 443)
    const split = fragment.indexOf(':')
    const port = split < 0 ? httpsPort : Number(fragment.slice(0, split))
    return encode(
      { host: link.hostname, port, httpsPort },
      fragment.slice(split + 1),
      'public',
      true,
    )
  }
  const address = link.searchParams.get('address') ?? ''
  const httpsPort = link.searchParams.get('https') ?? ''
  const { code, identity } = readDirect(fragment)
  return encode(parseAddress(address, httpsPort), code, identity, false)
}

export function parseInvitationLink(text: string) {
  if (text.length > 512 || !/^(?:sideband:\/\/join\?|https:\/\/)/.test(text))
    throw new Error(INVALID)
  try {
    // Only accept what the host can generate. This also rejects duplicate
    // parameters, extra data and alternate encodings of the visible host.
    const { link, fields } = decode(new URL(text))
    if (link === text) return fields
  } catch {
    // Parser exceptions can contain the secret.
  }
  throw new Error(INVALID)
}

/** The private link is the only authority. An extra address, link or code
 * cannot override the destination, trust policy or code in that link. */
export function parseServerInvitation(text: string) {
  if (text.length > 2048) throw new Error(INVALID)
  const [title, ...lines] = text
    .split(/\r\n?|\n/)
    .map((line) => line.trim())
    .filter(Boolean)
  // Direct messages have one installation step. A verified HTTPS invitation
  // already offers installation on its own page. Neither may supply two joins.
  const direct = lines[0] !== invitationInstruction
  if (direct) {
    const step = lines.shift()
    if (step === installFirst) {
      const download = buildDownload()
      if (!download || lines.shift() !== download.url) throw new Error(INVALID)
    } else if (step !== askHost) throw new Error(INVALID)
  }
  const [instruction, link, server, expires, extra] = lines
  if (
    !title?.startsWith('Join ') ||
    !title.endsWith(' on Sideband') ||
    instruction !== invitationInstruction ||
    !link ||
    direct !== link.startsWith('sideband://') ||
    (expires && !expires.startsWith('Expires: ')) ||
    extra ||
    title.includes('://') ||
    expires?.includes('://')
  )
    throw new Error(INVALID)
  const parsed = parseInvitationLink(link)
  if (server !== 'Server: ' + parsed.address) throw new Error(INVALID)
  return parsed
}
