import { useCallback, useRef, useState, useSyncExternalStore } from 'react'
import { ArrowUpRight, Cloud, Gamepad2, Globe, MapPin, Music, Play, X } from 'lucide-react'
import type { BridgePreview } from '../../lib/generated/BridgePreview'
import { useDisplay } from '../display/preferences'
import { useTime } from '../display/time'
import { type Invitation, reviewInvitation } from '../onboarding/app-links'
import { useVisibleBlob } from './useMedia'
import { cancelFile, transferFile } from './attachments'
import { errorText, openChatLink } from './api'
import { safeLink } from './rich-model'
import { messageCards, previewLinks, provider, timeLabel, youtube } from './link-model'
import './link-cards.css'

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

function Mark({ site }: { site: string }) {
  if (site === 'Google Maps') return <MapPin size={18} color="var(--coral)" aria-hidden />
  if (site === 'Google Photos') return <i className="link-photos" aria-hidden />
  if (site === 'YouTube')
    return (
      <i className="link-youtube" aria-hidden>
        <Play fill="currentColor" size={10} />
      </i>
    )
  if (site === 'Bluesky')
    return (
      <svg aria-hidden viewBox="0 0 20 20" width="18" height="18" fill="#56acff">
        <path d="M10 9C7 3 1 0 1 3L2 9Q2 11 6 11Q0 12 6 17Q9 19 10 13Q11 19 14 17Q20 12 14 11Q18 11 18 9L19 3C19 0 13 3 10 9" />
      </svg>
    )
  if (site === 'X')
    return (
      <span aria-hidden className="link-x">
        𝕏
      </span>
    )
  if (site === 'Nostr')
    return (
      <svg aria-hidden width="18" height="18" viewBox="0 0 18 18">
        <path fill="#c2a1ff" d="M1 15L3 5Q9 -4 16 6L17 16L12 13L9 17L5 13Z" />
        <circle cx="7" cy="7" r="1.5" />
        <circle cx="12" cy="7" r="1.5" />
      </svg>
    )
  if (site === 'Sideband')
    return <img src="/brand/sideband-mark.svg" width="24" height="24" alt="" />
  const Icon =
    site === 'SoundCloud' ? Cloud : music.has(site) ? Music : site === 'Steam' ? Gamepad2 : Globe
  return <Icon size={16} aria-hidden />
}

export function DraftLinks({
  text,
  removed,
  toggle,
  busy,
}: {
  text: string
  removed: readonly string[]
  toggle: (key: string) => void
  busy: boolean
}) {
  const enabled = useDisplay((s) => s.linkPreviews)
  if (!enabled) return null
  const links = previewLinks(text, removed)
  if (!links.length) return null
  return (
    <div className="draft-links">
      {links.map(({ key, site }, i) =>
        removed.includes(key) ? (
          <div className="draft-link removed" key={key}>
            <span role="status">Preview removed</span>
            <button disabled={busy} type="button" onClick={() => toggle(key)}>
              Undo
            </button>
          </div>
        ) : (
          <div className="draft-link" key={key}>
            <Mark site={site} />
            <div>
              <strong>{site}</strong>
              <small>Add a preview when sent</small>
            </div>
            <button
              type="button"
              aria-label={
                links.length === 1 ? 'Remove preview' : `Remove preview ${i + 1} from ${site}`
              }
              disabled={busy}
              onClick={() => toggle(key)}
            >
              <X size={16} />
            </button>
          </div>
        ),
      )}
    </div>
  )
}

type CardSource = { server: string; message: string; preview: BridgePreview }

function Thumbnail({ server, message, preview, slot = 0 }: CardSource & { slot?: number }) {
  const { url, title } = preview
  const load = useCallback(
    async (signal: AbortSignal) => {
      const transfer = crypto.randomUUID()
      signal.addEventListener('abort', () => void cancelFile(transfer), { once: true })
      const response = await transferFile({
        transfer,
        server,
        filename: 'thumbnail',
        save: false,
        preview: { message, url, ...(slot ? { slot } : {}) },
      })
      const image: { data: string; mime: string } = JSON.parse(response)
      if (!['image/png', 'image/jpeg', 'image/webp'].includes(image.mime))
        throw new Error('Unsupported thumbnail')
      return image
    },
    [server, message, url, slot],
  )
  const { container, media, fail, retry } = useVisibleBlob(load)
  if (slot === 3)
    return (
      <span className="link-avatar" ref={container}>
        {media?.url ? (
          <img src={media.url} alt="" onError={fail} />
        ) : (
          preview.details?.author?.slice(0, 1)
        )}
      </span>
    )
  return (
    <div className="link-thumbnail" ref={container}>
      {media?.url ? (
        <img src={media.url} alt={slot ? '' : title || 'Preview image'} onError={fail} />
      ) : media?.failed ? (
        <>
          <div role="status">
            Image unavailable<p>The link still works.</p>
          </div>
          <button type="button" className="button secondary" onClick={retry}>
            Try again
          </button>
        </>
      ) : (
        <span role="status">Loading image…</span>
      )}
    </div>
  )
}

function Published({ value }: { value?: string | null }) {
  const time = useTime()
  const date = value ? Date.parse(value) : NaN
  if (!Number.isFinite(date)) return null
  return (
    <time dateTime={new Date(date).toISOString()}>
      {time.addedOn(date)} · {time.clock.format(date)}
    </time>
  )
}

const hidden = new Set<string>()
function Card({
  source,
  identity,
  href,
  invite,
  secondary,
}: {
  source: CardSource
  identity: string
  href: string
  invite?: Invitation
  secondary: boolean
}) {
  const [hide, setHide] = useState(() => hidden.has(identity))
  const [error, setError] = useState('')
  const [play, setPlay] = useState(false)
  const moveFocus = useRef(false)
  const restoreFocus = useCallback((node: HTMLButtonElement | null) => {
    if (node && moveFocus.current) {
      moveFocus.current = false
      node.focus({ preventScroll: true })
    }
  }, [])
  const url = invite ? href : safeLink(href)
  if (!url || (!invite && !/^(?:https?|nostr):/.test(url))) return null
  if (hide)
    return (
      <button
        className="chat-preview-show"
        ref={restoreFocus}
        onClick={() => {
          hidden.delete(identity)
          moveFocus.current = true
          setHide(false)
        }}
      >
        Show link preview
      </button>
    )

  const { preview } = source
  const { details: d, description, title, imageUrl } = preview
  const parsed = new URL(url)
  const site = invite ? 'Sideband' : provider(parsed)
  const video = youtube(parsed)
  const post = social.has(site) || d?.kind === 'socialmediaposting'
  const profile =
    post &&
    (d?.kind === 'profile' || (site === 'Nostr' && /\/(npub1|nprofile1|p\/)/.test(parsed.pathname)))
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
  const name = title || site
  const author = d?.author || name
  const extra = [
    short && 'Shorts',
    d?.author,
    d?.duration && layout !== 'video' ? timeLabel(d.duration) : null,
    video?.start ? 'Starts at ' + timeLabel(video.start) : null,
    album &&
      (d?.count
        ? `${d.count} photos`
        : d?.kind === 'shared-video'
          ? 'Shared video'
          : d?.kind === 'shared-photo'
            ? 'Shared photo'
            : 'Shared album'),
  ]
    .filter(Boolean)
    .join('   ·   ')
  const open = () => {
    if (invite) reviewInvitation(url, invite)
    else void openChatLink(url).catch((e) => setError(errorText(e)))
  }
  const count = imageUrl
    ? layout === 'album'
      ? 1 + Math.min(2, d?.images ?? 0)
      : layout === 'post'
        ? 1 + Math.min(1, d?.images ?? 0)
        : 1
    : 0
  const gallery = count > 0 && (
    <div className="link-art" data-count={count}>
      {Array.from({ length: count }, (_, slot) => (
        <Thumbnail key={imageUrl + ':' + slot} {...source} slot={slot} />
      ))}
      {layout === 'album' && d?.count && d.count > count ? (
        <span className="link-badge">+{d.count - count}</span>
      ) : null}
      {layout === 'video' && d?.duration ? (
        <span className="link-badge">{timeLabel(d.duration)}</span>
      ) : null}
      {(layout === 'video' || (layout === 'direct' && d?.kind === 'direct-video')) && (
        <button
          className="link-play"
          aria-label={video ? 'Play video' : 'Open video'}
          onClick={(event) => {
            if (
              video &&
              /^https?:$/.test(window.location.protocol) &&
              (event.currentTarget.parentElement?.clientWidth ?? 0) >= 200
            )
              setPlay(true)
            else open()
          }}
        >
          <Play fill="currentColor" size={22} />
        </button>
      )}
    </div>
  )
  const sourceLine = (
    <div className="link-source">
      <Mark site={site} />
      <span>
        {site}
        {extra && layout !== 'compact' ? '   ·   ' + extra : ''}
      </span>
      <ArrowUpRight size={14} aria-hidden />
    </div>
  )
  const headline = <strong className="link-headline">{name}</strong>
  const summary =
    layout === 'compact' && map
      ? [description, 'Open in Maps'].filter(Boolean).join(' · ')
      : layout === 'compact' && extra
        ? extra
        : description
  const detail = summary && summary !== name ? <p>{summary}</p> : null

  return (
    <aside
      className="chat-link-card"
      data-layout={layout}
      data-art={music.has(site) ? 'square' : short || site === 'IMDb' ? 'portrait' : 'landscape'}
      aria-label="Link preview"
    >
      <button
        className="link-open"
        type="button"
        ref={restoreFocus}
        aria-label={invite ? 'View invite' : name}
        title={invite ? invite.address : url}
        onClick={open}
      />
      {layout === 'post' ? (
        <>
          <div className="link-author">
            {d?.avatar ? (
              <Thumbnail {...source} slot={3} />
            ) : (
              <span className="link-avatar">{author.slice(0, 1)}</span>
            )}
            <div>
              <strong>{author}</strong>
              {d?.handle && <small>{d.handle}</small>}
            </div>
            <div className="link-site">
              <Mark site={site} />
              {site !== 'X' && site}
            </div>
          </div>
          {description && description !== author && <p>{description}</p>}
          {d?.quote && (
            <blockquote>
              <strong>{d.quoteAuthor}</strong>
              <p>{d.quote}</p>
            </blockquote>
          )}
          {gallery}
          <footer>
            {profile ? site + ' profile' : <Published value={d?.published} />}
            <span>{profile ? 'Open profile' : 'Open post'} ↗</span>
          </footer>
        </>
      ) : layout === 'invite' ? (
        <>
          <Mark site="Sideband" />
          <div>
            <small>Sideband invitation</small>
            {headline}
          </div>
          <span>View invite</span>
        </>
      ) : layout === 'map' ? (
        <>
          {gallery}
          <footer>
            <Mark site={site} />
            <div>
              {headline}
              {detail}
            </div>
            <span>Open in Maps ↗</span>
          </footer>
        </>
      ) : layout === 'direct' ? (
        <>
          {gallery}
          <footer>
            {d?.kind === 'direct-video' && <Play size={16} aria-hidden />}
            {site} · {name}
            <ArrowUpRight size={14} aria-hidden />
          </footer>
        </>
      ) : layout === 'article' ? (
        <>
          {sourceLine}
          {headline}
          {detail}
          {gallery}
        </>
      ) : (
        <>
          {play && video ? (
            <iframe
              className="link-player"
              sandbox="allow-scripts allow-same-origin"
              title={name}
              src={video.player}
              referrerPolicy="strict-origin"
              allowFullScreen
            />
          ) : (
            gallery
          )}
          <div className="link-caption">
            {sourceLine}
            {headline}
            {layout === 'compact' && detail}
          </div>
        </>
      )}
      <button
        className="link-hide"
        aria-label="Hide link preview"
        onClick={() => {
          hidden.add(identity)
          moveFocus.current = true
          setPlay(false)
          setHide(true)
        }}
      >
        <X size={16} aria-hidden />
      </button>
      {error && <p role="alert">{error}</p>}
    </aside>
  )
}

const compactWindow =
  typeof window.matchMedia === 'function' ? window.matchMedia('(max-width: 900px)') : undefined
function observeWindow(update: () => void) {
  compactWindow?.addEventListener('change', update)
  return () => compactWindow?.removeEventListener('change', update)
}

export function LinkCards({
  server,
  message,
  conversation,
  content,
  previews,
}: {
  server: string
  message: string
  conversation: string
  content?: string
  previews: BridgePreview[]
}) {
  const enabled = useDisplay((s) => s.linkPreviews)
  if (!enabled || (!previews.length && !content?.includes('/join'))) return null
  const cards = messageCards(content, previews)
  if (!cards.length) return null
  return <CardList cards={cards} conversation={conversation} message={message} server={server} />
}

function CardList({
  cards,
  conversation,
  message,
  server,
}: {
  cards: ReturnType<typeof messageCards>
  conversation: string
  message: string
  server: string
}) {
  const small = useSyncExternalStore(observeWindow, () => compactWindow?.matches ?? false)
  return (
    <div className="chat-links">
      {cards.map(({ preview, href, invite }, i) => {
        const identity = JSON.stringify([server, conversation, message, invite ? i : preview.url])
        return (
          <Card
            key={identity}
            source={{ server, message, preview }}
            identity={identity}
            href={href}
            invite={invite}
            secondary={i > 0 || (small && cards.length === 3)}
          />
        )
      })}
    </div>
  )
}
