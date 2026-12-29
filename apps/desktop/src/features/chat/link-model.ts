import type { BridgePreview } from '../../lib/generated/BridgePreview'
import type { ThumbnailSize } from './attachments'
import type { timeFormats } from '../display/time'
import { parseInvitationLink } from '../onboarding/invitation-link'
import { nostrLink, safeLink } from './rich-model'

type Details = NonNullable<BridgePreview['details']>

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
  'maps.apple.com': 'Apple Maps',
  'maps.apple': 'Apple Maps',
  'openstreetmap.org': 'OpenStreetMap',
  'osm.org': 'OpenStreetMap',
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
  'steamcommunity.com': 'Steam',
  's.team': 'Steam',
  'gog.com': 'GOG',
  'itch.io': 'itch.io',
  'xbox.com': 'Xbox',
  'playstation.com': 'PlayStation',
  'store.playstation.com': 'PlayStation',
  'nintendo.com': 'Nintendo',
  'modrinth.com': 'Modrinth',
  'imdb.com': 'IMDb',
  'reddit.com': 'Reddit',
  'old.reddit.com': 'Reddit',
  'redd.it': 'Reddit',
  'github.com': 'GitHub',
  'music.youtube.com': 'YouTube Music',
  'tidal.com': 'Tidal',
  'listen.tidal.com': 'Tidal',
  'deezer.com': 'Deezer',
  'link.deezer.com': 'Deezer',
  'mixcloud.com': 'Mixcloud',
  'podcasts.apple.com': 'Apple Podcasts',
  'kick.com': 'Kick',
  'dailymotion.com': 'Dailymotion',
  'dai.ly': 'Dailymotion',
}
const withoutWww = (host: string) => host.replace(/^www\./, '')
export function provider(url: URL) {
  const host = withoutWww(url.hostname)
  if (url.protocol === 'nostr:') return 'Nostr'
  if (url.protocol === 'sideband:') return 'Sideband'
  if (host === 'google.com' && /^\/maps(?:\/|$)/.test(url.pathname)) return 'Google Maps'
  if (host === 'wikipedia.org' || host.endsWith('.wikipedia.org')) return 'Wikipedia'
  if (host === 'bandcamp.com' || host.endsWith('.bandcamp.com')) return 'Bandcamp'
  if (host.endsWith('.itch.io')) return 'itch.io'
  return Object.hasOwn(hosts, host) ? hosts[host]! : host
}

export function timeLabel(seconds: number) {
  return [Math.floor(seconds / 3600) || null, Math.floor(seconds / 60) % 60, seconds % 60]
    .filter((n) => n !== null)
    .map((n, i) => String(n).padStart(i ? 2 : 1, '0'))
    .join(':')
}
/** “UTC+2”, for a number of minutes ahead of UTC. */
function zoneLabel(ahead: number) {
  const minutes = Math.abs(ahead)
  const rest = minutes % 60 ? ':' + String(minutes % 60).padStart(2, '0') : ''
  return 'UTC' + (minutes ? (ahead < 0 ? '−' : '+') + Math.floor(minutes / 60) + rest : '')
}
/**
 * When an event starts: “Sat 12 Jun, 20:00 UTC+2”. Doors open at the time
 * written for the venue, wherever the reader is. A time in UTC, or of
 * something online, is the reader's own. A site that gives no zone gets none.
 */
export function startLabel(value: string, online: boolean, time: ReturnType<typeof timeFormats>) {
  const [, day, clock, zone] =
    /^(\d{4}-\d\d-\d\d)(?:T(\d\d:\d\d)[\d:.]*(Z|[+-]\d\d:?\d\d)?)?$/.exec(value) ?? []
  if (!day) return ''
  const own = clock && zone && (online || zone === 'Z')
  const at = new Date(own ? value : `${day}T${clock ?? '00:00'}`)
  if (!Number.isFinite(+at)) return ''
  if (!clock) return time.weekday.format(at)
  const [, sign, hours, minutes] = /^([+-])(\d\d):?(\d\d)$/.exec(zone ?? '') ?? []
  const ahead = own
    ? -at.getTimezoneOffset()
    : (Number(hours) * 60 + Number(minutes)) * (sign === '-' ? -1 : 1)
  return [
    time.weekday.format(at) + ', ' + time.clock.format(at),
    zone && Number.isFinite(ahead) && zoneLabel(ahead),
  ]
    .filter(Boolean)
    .join(' ')
}
/** “2.4 MB”, counted the way websites and file managers do. */
function sizeLabel(bytes: number) {
  const units = ['bytes', 'KB', 'MB', 'GB', 'TB']
  let unit = 0
  while (bytes >= 999.5 && unit < units.length - 1) {
    bytes /= 1000
    unit++
  }
  return `${bytes < 99.95 && unit > 1 ? Number(bytes.toFixed(1)) : Math.round(bytes)} ${units[unit]}`
}
/**
 * The line of short facts on a card, or nothing when the site has none. A
 * full card has the author beside the site already.
 */
export function factLine(
  details: Details | undefined,
  time: ReturnType<typeof timeFormats>,
  full = false,
) {
  if (!details) return ''
  const { facts, starts, kind, author, size } = details
  return [
    starts && startLabel(starts, facts.includes('Online'), time),
    (kind === 'book' || games.has(kind ?? '')) && !full && author,
    ...facts,
    size && sizeLabel(size),
  ]
    .filter(Boolean)
    .join('   ·   ')
}
// Games, and what players make and share around them.
const games = new Set(['game', 'game-item', 'game-picture', 'game-profile', 'game-mod'])
// These are small cards everywhere. A game has room for its artwork.
const smallGames = new Set(['game-item', 'game-profile', 'game-mod'])
// These have dates of their own, which are not when the page was written.
const undated = new Set(['book', 'event', 'movie', 'product'])
/** The day a page was published: “12 Jun 2026”. */
export function publishedLabel(details: Details | undefined, time: ReturnType<typeof timeFormats>) {
  const { published, kind } = details ?? {}
  if (!published || undated.has(kind ?? '') || !/^\d{4}-\d\d-\d\d/.test(published)) return ''
  // A day on its own is that day everywhere.
  const at = new Date(published.length === 10 ? published + 'T00:00' : published)
  return Number.isFinite(+at) ? time.mediumDate.format(at) : ''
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
/** What the server calls the link that `text` is, or null when it is more or less than one. */
export function linkKey(text: string) {
  const [link] = tokens(text)
  return link?.raw === text ? link.key : null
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

const music = new Set([
  'Spotify',
  'SoundCloud',
  'Apple Music',
  'YouTube Music',
  'Bandcamp',
  'Tidal',
  'Deezer',
  'Mixcloud',
  'Apple Podcasts',
])
// What a piece of music, a podcast or a video is, on any site. A card is kept
// for a day, so a stream is never said to be live now. A length says enough
// about a video.
const works = new Map([
  ['song', 'Song'],
  ['album', 'Album'],
  ['playlist', 'Playlist'],
  ['mix', 'Mix'],
  ['artist', 'Artist'],
  ['show', 'Podcast'],
  ['episode', 'Episode'],
  ['channel', 'Channel'],
  ['stream', 'Stream'],
  ['recording', 'Recording'],
  ['clip', 'Clip'],
  ['video', ''],
])
/** Those with a square cover. A playlist can also be one of videos. */
const covers = new Set(['song', 'album', 'mix', 'artist', 'show', 'episode'])
/** The words for what a link is. */
export const kindLabel = (kind?: string | null) =>
  kind === 'feed' ? 'Feed' : works.get(kind ?? '') || null
const social = new Set(['X', 'Bluesky', 'Nostr', 'Mastodon'])
const maps = new Set(['Google Maps', 'Apple Maps', 'OpenStreetMap'])
const compact = new Set([
  ...music,
  'Twitch',
  'IMDb',
  'GitHub',
  'Wikipedia',
  'Reddit',
  'Vimeo',
  'Kick',
  'Dailymotion',
])
const gameSites = new Set([
  'Steam',
  'GOG',
  'itch.io',
  'Xbox',
  'PlayStation',
  'Nintendo',
  'Modrinth',
])
const videoSites = new Set(['YouTube', 'Vimeo', 'Twitch', 'Kick', 'Dailymotion'])
const videoKinds = new Set([
  'direct-video',
  'shared-video',
  'video',
  'videoobject',
  'video.other',
  'stream',
  'recording',
  'clip',
])
export const isMusic = (site: string) => music.has(site)
export const isGameSite = (site: string) => gameSites.has(site)
export const isMap = (site: string) => maps.has(site)

function host(value?: string | null) {
  const url = value ? 'https://' + value + '/' : ''
  return URL.canParse(url) && new URL(url).host === value ? new URL(url) : null
}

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
  const shared = invite ? 'Sideband' : provider(parsed)
  // A short link is named after the site it leads to, which only the server's
  // own redirect check can say. A provider's short links are its own.
  const landed = shared === withoutWww(parsed.hostname) && host(d?.landed)
  const site = landed ? provider(landed) : shared
  const file = d?.kind === 'file'
  const post = social.has(site) || d?.kind === 'socialmediaposting'
  const map = isMap(site)
  const album = site === 'Google Photos'
  const direct =
    d?.kind === 'direct-image' ||
    d?.kind === 'direct-video' ||
    (d?.kind === 'game-picture' && !!imageUrl)
  const short = site === 'YouTube' && parsed.pathname.startsWith('/shorts/')
  // A channel or a list has nothing to play. Behind a short link, only the
  // server knows what it is.
  const playable =
    site === 'YouTube' &&
    (landed ? !works.has(d?.kind ?? '') || videoKinds.has(d?.kind ?? '') : !!youtube(parsed))
  const work = works.has(d?.kind ?? '') && !post
  const layout = invite
    ? 'invite'
    : file ||
        secondary ||
        compact.has(site) ||
        smallGames.has(d?.kind ?? '') ||
        (d?.kind === 'game-picture' && !imageUrl) ||
        short ||
        ((site === 'YouTube' || work) && !playable) ||
        ((map || album) && !imageUrl) ||
        // A map card has no line that could name the shared site.
        (map && landed) ||
        d?.kind === 'directions'
      ? 'compact'
      : playable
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
    /** Whether its picture is a square cover, icon or portrait. */
    square:
      music.has(site) ||
      (work && covers.has(d?.kind ?? '')) ||
      d?.kind === 'game-profile' ||
      d?.kind === 'game-mod',
    /** The shared site, when the link leads to another one. */
    via: landed ? shared : null,
    /** The format of a linked file, in place of a picture. */
    format: file ? d.format : null,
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
