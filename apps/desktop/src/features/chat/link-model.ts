import type { BridgePreview } from '../../lib/generated/BridgePreview'
import type { ThumbnailSize } from './attachments'
import { parseInvitationLink } from '../onboarding/invitation-link'
import { nostrLink, safeLink } from './rich-model'

// Match providers by exact host. Page-supplied site names cannot choose the
// provider, control where a click goes or supply the embedded player URL.
const hosts: Record<string, string> = {
  'youtube.com': 'YouTube',
  'm.youtube.com': 'YouTube',
  'youtu.be': 'YouTube',
  'x.com': 'X',
  'twitter.com': 'X',
  'mobile.twitter.com': 'X',
  'bsky.app': 'Bluesky',
  'maps.app.goo.gl': 'Google Maps',
  'maps.google.com': 'Google Maps',
  'photos.app.goo.gl': 'Google Photos',
  'photos.google.com': 'Google Photos',
  'njump.me': 'Nostr',
  'primal.net': 'Nostr',
  'nostr.band': 'Nostr',
  'nostrudel.ninja': 'Nostr',
  'mastodon.social': 'Mastodon',
  'vimeo.com': 'Vimeo',
  'player.vimeo.com': 'Vimeo',
  'twitch.tv': 'Twitch',
  'clips.twitch.tv': 'Twitch',
  'open.spotify.com': 'Spotify',
  'soundcloud.com': 'SoundCloud',
  'music.apple.com': 'Apple Music',
  'store.steampowered.com': 'Steam',
  'imdb.com': 'IMDb',
  'reddit.com': 'Reddit',
  'old.reddit.com': 'Reddit',
  'redd.it': 'Reddit',
  'github.com': 'GitHub',
}
export function provider(url: URL) {
  const host = url.hostname.replace(/^www\./, '')
  if (url.protocol === 'nostr:') return 'Nostr'
  if (url.protocol === 'sideband:') return 'Sideband'
  if (host === 'google.com' && /^\/maps(?:\/|$)/.test(url.pathname)) return 'Google Maps'
  if (host === 'wikipedia.org' || host.endsWith('.wikipedia.org')) return 'Wikipedia'
  return Object.hasOwn(hosts, host) ? hosts[host]! : host
}

export function timeLabel(seconds: number) {
  return [Math.floor(seconds / 3600) || null, Math.floor(seconds / 60) % 60, seconds % 60]
    .filter((n) => n !== null)
    .map((n, i) => String(n).padStart(i ? 2 : 1, '0'))
    .join(':')
}
export function youtube(url: URL) {
  if (provider(url) !== 'YouTube') return
  const [, path, next] = url.pathname.split('/')
  const id =
    url.hostname === 'youtu.be'
      ? path
      : path === 'watch'
        ? url.searchParams.get('v')
        : ['live', 'shorts', 'embed'].includes(path ?? '')
          ? next
          : null
  if (!id || !/^[-\w]{11}$/.test(id)) return
  const time =
    url.searchParams.get('t') ??
    url.searchParams.get('start') ??
    url.hash.slice(1).replace(/^t=/, '')
  const parts = /^(?:(\d{1,4})h)?(?:(\d{1,5})m)?(?:(\d{1,7})s?)?$/.exec(time)
  const start = parts
    ? Number(parts[1] ?? 0) * 3600 + Number(parts[2] ?? 0) * 60 + Number(parts[3] ?? 0)
    : 0
  return {
    id,
    start,
    player: `https://www.youtube-nocookie.com/embed/${id}?start=${start}&playsinline=1`,
  }
}

// Mirror the server's token boundaries and canonical cache key. Keep the
// original fragment only in the message (in particular, invitation secrets).
function tokens(text: string) {
  const result = []
  for (const m of text.matchAll(
    /(?:https?:\/\/|nostr:|sideband:\/\/join\?)[^\s<>"'\u007f-\uffff]+/gi,
  )) {
    const raw = m[0].replace(/[.,;:!?)]+$/, '')
    if (text[m.index - 1] === '<' && text[m.index + raw.length] === '>') continue
    let invite
    if (raw.startsWith('sideband:') || raw.includes('/join#')) {
      try {
        invite = parseInvitationLink(raw)
      } catch {
        /* An ordinary web page can also have a fragment. */
      }
    }
    const destination = invite ? raw : safeLink(raw)
    if (!destination) continue
    const url = new URL(destination)
    if (raw.startsWith('https://nostrudel.ninja/#/u/')) {
      const id = url.hash.slice(4)
      if (!/^(?:npub|nprofile)1/.test(id) || !nostrLink('nostr:' + id)) continue
      url.pathname = '/u/' + id
    }
    url.hash = ''
    result.push({
      raw,
      key: invite ? raw : url.href,
      site: invite ? 'Sideband' : provider(url),
      invite,
      at: m.index,
    })
  }
  return result
}
export function previewLinks(text: string, removed: readonly string[] = []) {
  const found = new Map<string, ReturnType<typeof tokens>[number]>()
  let slots = 3
  for (const link of tokens(text)) {
    if (found.has(link.key)) continue
    if (!removed.includes(link.key)) {
      if (!slots) continue
      slots--
    }
    found.set(link.key, link)
  }
  return Array.from(found.values())
}

// Angle brackets are the existing server-side opt-out. Wrap every occurrence
// of the selected URL so a duplicate can't silently re-enable its preview.
export function suppressLinks(text: string, removed: readonly string[]) {
  if (!removed.length) return text
  let value = '',
    last = 0
  for (const { key, raw, at } of tokens(text)) {
    if (!removed.includes(key)) continue
    value += text.slice(last, at) + '<' + raw + '>'
    last = at + raw.length
  }
  return value + text.slice(last)
}

export function messageCards(text: string | undefined, previews: BridgePreview[]) {
  if (text === undefined)
    return previews.map((preview) => ({ preview, href: preview.url, invite: undefined }))
  const cards = new Map(previews.map((card) => [card.url, card]))
  // A malformed NIP-19 checksum can pass local syntax checks. The server's
  // verified card list decides which URLs actually occupy a slot.
  const selected = new Set<string>()
  return tokens(text).flatMap(({ invite, key, raw }) => {
    if (selected.size >= 3 || selected.has(key)) return []
    const preview: BridgePreview | undefined = invite
      ? { url: raw, title: invite.address, description: null, siteName: 'Sideband', imageUrl: null }
      : cards.get(key)
    if (!preview) return []
    selected.add(key)
    return [{ preview, href: raw, invite }]
  })
}

const music = new Set(['Spotify', 'SoundCloud', 'Apple Music'])
const social = new Set(['X', 'Bluesky', 'Nostr', 'Mastodon'])
const compact = new Set([
  ...music,
  'Twitch',
  'Steam',
  'IMDb',
  'GitHub',
  'Wikipedia',
  'Reddit',
  'Vimeo',
])
const videoSites = new Set(['YouTube', 'Vimeo', 'Twitch'])
const videoKinds = new Set(['direct-video', 'shared-video', 'video', 'videoobject', 'video.other'])
export const isMusic = (site: string) => music.has(site)

/** What a link's card looks like, or null when it has no safe destination. */
export function cardFace(
  preview: BridgePreview,
  href: string,
  invite: boolean,
  secondary: boolean,
) {
  const url = invite ? href : safeLink(href)
  if (!url || (!invite && !/^(?:https?|nostr):/.test(url))) return null
  const { details: d, imageUrl } = preview
  const parsed = new URL(url)
  const site = invite ? 'Sideband' : provider(parsed)
  const post = social.has(site) || d?.kind === 'socialmediaposting'
  const map = site === 'Google Maps'
  const album = site === 'Google Photos'
  const direct = d?.kind === 'direct-image' || d?.kind === 'direct-video'
  const short = site === 'YouTube' && parsed.pathname.startsWith('/shorts/')
  const layout = invite
    ? 'invite'
    : secondary ||
        compact.has(site) ||
        short ||
        ((map || album) && !imageUrl) ||
        d?.kind === 'directions'
      ? 'compact'
      : site === 'YouTube'
        ? 'video'
        : map
          ? 'map'
          : album
            ? 'album'
            : post && !(site === 'Nostr' && d?.kind === 'article')
              ? 'post'
              : direct
                ? 'direct'
                : 'article'
  const count = !imageUrl
    ? 0
    : layout === 'album'
      ? 1 + Math.min(2, d?.images ?? 0)
      : layout === 'post'
        ? 1 + Math.min(1, d?.images ?? 0)
        : 1
  return {
    url,
    parsed,
    site,
    post,
    map,
    album,
    short,
    layout,
    name: preview.title || site,
    /** How many images it shows, apart from a portrait. */
    count,
    /** Whether they open in the image viewer. A video plays and a map opens in Maps. */
    enlarges: count > 0 && !map && !videoSites.has(site) && !videoKinds.has(d?.kind ?? ''),
  }
}

/** A link as it is shown next to a title. The host stays readable. */
export function address(link: string) {
  const { protocol, host, pathname, search, hash } = new URL(link)
  if (!/^https?:$/.test(protocol)) return link
  return host.replace(/^www\./, '') + (pathname === '/' ? '' : pathname) + search + hash
}

/** The most pixels in each copy the server makes for a card. */
export const thumbnailBounds = {
  small: [320, 480],
  medium: [640, 960],
  large: [1040, 1560],
} as const
/** The most pixels in the copy for the image viewer. */
export const viewerBounds = [1600, 1200] as const

// A picture in a compact card or beside others takes less room. `slot` is its
// place on the card, and `dense` a screen with more than one pixel per point.
export function thumbnailSize(card: {
  compact: boolean
  beside: boolean
  slot: number
  dense: boolean
}): ThumbnailSize {
  if (card.compact) return 'small'
  if (card.beside) return card.dense || !card.slot ? 'medium' : 'small'
  return card.dense ? 'large' : 'medium'
}
