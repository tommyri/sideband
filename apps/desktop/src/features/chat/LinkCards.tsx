import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react'
import {
  ArrowUpRight,
  Check,
  Cloud,
  Copy as CopyIcon,
  Gamepad2,
  Globe,
  MapPin,
  Maximize,
  Music,
  Play,
  X,
} from 'lucide-react'
import type { BridgePreview } from '../../lib/generated/BridgePreview'
import { useDisplay } from '../display/preferences'
import { useTime } from '../display/time'
import { type Invitation, reviewInvitation } from '../onboarding/app-links'
import { useVisibleBlob } from './useMedia'
import { fit, type Fit } from './artwork'
import { previewImage, type ThumbnailSize } from './attachments'
import { errorText, openChatLink } from './api'
import { focusComposer } from './navigation'
import { LinkViewer, type Copy, type LinkImage } from './LinkViewer'
import {
  cardFace,
  factLine,
  isGameSite,
  isMap,
  isMusic,
  kindLabel,
  messageCards,
  previewLinks,
  publishedLabel,
  thumbnailSize,
  timeLabel,
  youtube,
} from './link-model'
import { cardIdentity, hideCard, useHiddenCards } from './link-visibility'
import './link-cards.css'

function Mark({ site }: { site: string }) {
  if (isMap(site)) return <MapPin size={18} color="var(--coral)" aria-hidden />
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
    site === 'SoundCloud' ? Cloud : isMusic(site) ? Music : isGameSite(site) ? Gamepad2 : Globe
  return <Icon size={16} aria-hidden />
}

// The sites with a drawing of their own in `Mark`.
const drawn = new Set([
  'Google Maps',
  'Apple Maps',
  'OpenStreetMap',
  'Google Photos',
  'YouTube',
  'Bluesky',
  'X',
  'Nostr',
  'Sideband',
  'SoundCloud',
  'Spotify',
  'Apple Music',
  'Steam',
])
function SiteMark({ source, site }: { source: CardSource; site: string }) {
  return source.preview.details?.icon && !drawn.has(site) ? (
    <SiteIcon {...source} site={site} />
  ) : (
    <Mark site={site} />
  )
}
/** The site's own icon. The globe stays until it is there, or when it isn't. */
function SiteIcon({ server, message, preview, site }: CardSource & { site: string }) {
  const { url } = preview
  const load = useCallback(
    (signal: AbortSignal) => previewImage(signal, server, { message, url, slot: 4, size: 'icon' }),
    [server, message, url],
  )
  const { container, media, fail } = useVisibleBlob(load)
  const [shown, setShown] = useState<Fit>()
  return (
    <span className="link-icon" data-fit={media?.url && shown} ref={container}>
      {media?.url ? (
        <img
          src={media.url}
          alt=""
          onLoad={({ currentTarget }) => setShown(fit(currentTarget, media.mime === 'image/webp'))}
          onError={fail}
        />
      ) : (
        <Mark site={site} />
      )}
    </span>
  )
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

/** How the cards of a message share one image viewer. */
type Desk = {
  open: (key: string) => void
  /** The button that opens an image, to return to. */
  button: (key: string, node: HTMLButtonElement | null) => void
  /** What a card shows, until the viewer has something larger. */
  copy: (key: string, copy?: Copy) => void
}
type Enlarge = { key: string; label: string; desk: Desk }

// `alone` when the card shows one picture. The server can then use another of
// the page's photos in its place without repeating one already on the card.
function Thumbnail({
  server,
  message,
  preview,
  slot = 0,
  alone = false,
  size = 'small',
  enlarge,
}: CardSource & {
  slot?: number
  alone?: boolean
  size?: ThumbnailSize
  enlarge?: Enlarge
}) {
  const { url, title } = preview
  const load = useCallback(
    (signal: AbortSignal) =>
      previewImage(signal, server, {
        message,
        url,
        ...(slot ? { slot } : {}),
        ...(alone ? { alone } : {}),
        size,
      }),
    [server, message, url, slot, alone, size],
  )
  const { container, media, fail, retry } = useVisibleBlob(load)
  const [shown, setShown] = useState<Fit>()
  const { key, desk, label } = enlarge ?? {}
  const picture = media?.url
  useEffect(() => {
    if (key && desk && picture) return () => desk.copy(key)
  }, [key, desk, picture])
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
  const image = picture && (
    <img
      src={picture}
      alt={slot ? '' : title || 'Preview image'}
      onLoad={({ currentTarget: node }) => {
        const found = fit(node, media.mime === 'image/webp')
        setShown(found)
        if (key)
          desk?.copy(key, {
            url: picture,
            width: node.naturalWidth,
            height: node.naturalHeight,
            fit: found,
          })
      }}
      onError={fail}
    />
  )
  return (
    <div className="link-thumbnail" data-fit={picture && shown} ref={container}>
      {image ? (
        key && desk ? (
          <button
            type="button"
            className="link-enlarge"
            aria-label={label}
            aria-haspopup="dialog"
            ref={(node) => desk.button(key, node)}
            onClick={() => desk.open(key)}
          >
            {image}
            <span className="link-enlarge-mark">
              <Maximize size={18} aria-hidden />
            </span>
          </button>
        ) : (
          image
        )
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

/** Copies the link as it was shared, with its timestamp and fragment. */
function CopyLink({ link, fail }: { link: string; fail: (error: unknown) => void }) {
  const [copied, setCopied] = useState(0)
  useEffect(() => {
    if (!copied) return
    const timer = setTimeout(() => setCopied(0), 2000)
    return () => clearTimeout(timer)
  }, [copied])
  return (
    <>
      <button
        type="button"
        className="link-copy"
        aria-label="Copy link"
        title="Copy link"
        data-copied={copied ? '' : undefined}
        onClick={() =>
          void navigator.clipboard.writeText(link).then(() => setCopied((n) => n + 1), fail)
        }
      >
        {copied ? (
          <>
            <Check size={16} aria-hidden /> Copied
          </>
        ) : (
          <CopyIcon size={16} aria-hidden />
        )}
      </button>
      <span className="sr-only" role="status">
        {copied ? 'Link copied' : ''}
      </span>
    </>
  )
}

function Card({
  source,
  link,
  face,
  invite,
  dense,
  hide,
  setHide,
  enlarge,
}: {
  source: CardSource
  /** The link as it was shared. */
  link: string
  face: NonNullable<ReturnType<typeof cardFace>>
  invite?: Invitation
  dense: boolean
  hide: boolean
  setHide: (hide: boolean) => void
  enlarge: (slot: number) => Enlarge | undefined
}) {
  const time = useTime()
  const [error, setError] = useState('')
  const [play, setPlay] = useState(false)
  const moveFocus = useRef(false)
  const restoreFocus = useCallback((node: HTMLButtonElement | null) => {
    if (node && moveFocus.current) {
      moveFocus.current = false
      node.focus({ preventScroll: true })
    }
  }, [])
  if (hide)
    return (
      <button
        className="chat-preview-show"
        ref={restoreFocus}
        onClick={() => {
          moveFocus.current = true
          setHide(false)
        }}
      >
        Show link preview
      </button>
    )

  const { preview } = source
  const { details: d, description, imageUrl } = preview
  const { url, parsed, site, via, format, post, map, album, short, square, layout, name, count } =
    face
  const video = youtube(parsed)
  const profile =
    post &&
    (d?.kind === 'profile' || (site === 'Nostr' && /\/(npub1|nprofile1|p\/)/.test(parsed.pathname)))
  const author = d?.author || name
  const label = kindLabel(d?.kind)
  const extra = [
    short && 'Shorts',
    d?.author,
    label,
    d?.count && label && !album ? `${d.count} ${d.count === 1 ? 'track' : 'tracks'}` : null,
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
    layout === 'article' && publishedLabel(d, time),
  ]
    .filter(Boolean)
    .join('   ·   ')
  const open = () => {
    if (invite) reviewInvitation(url, invite)
    else void openChatLink(url).catch((e) => setError(errorText(e)))
  }
  const size = (slot: number) =>
    thumbnailSize({ compact: layout === 'compact', beside: count > 1, slot, dense })
  const gallery = count > 0 && (
    <div className="link-art" data-count={count}>
      {Array.from({ length: count }, (_, slot) => (
        <Thumbnail
          key={[imageUrl, slot, size(slot)].join(' ')}
          {...source}
          slot={slot}
          alone={count === 1}
          size={size(slot)}
          enlarge={enlarge(slot)}
        />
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
      <SiteMark source={source} site={site} />
      <span>
        {site}
        {via ? '   ·   via ' + via : ''}
        {extra && layout !== 'compact' ? '   ·   ' + extra : ''}
      </span>
      <ArrowUpRight size={14} aria-hidden />
    </div>
  )
  const headline = <strong className="link-headline">{name}</strong>
  const summary =
    layout === 'compact' && map
      ? [description, 'Open in Maps'].filter(Boolean).join(' · ')
      : (layout === 'compact' && (factLine(d, time) || extra)) || description
  const facts = layout === 'article' && factLine(d, time, true)
  // The first lines of a file keep their line breaks and indentation.
  const code = layout === 'article' && d?.kind === 'snippet' && summary?.includes('\n')
  const detail =
    summary && summary !== name ? (
      code ? (
        <pre className="link-code">{summary}</pre>
      ) : (
        <p>{summary}</p>
      )
    ) : null

  return (
    <aside
      className="chat-link-card"
      data-layout={layout}
      data-art={square ? 'square' : short || site === 'IMDb' ? 'portrait' : 'landscape'}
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
            <div className="link-site" data-via={via ? '' : undefined}>
              <SiteMark source={source} site={site} />
              {via ? site + ' · via ' + via : site !== 'X' && site}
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
            {d?.kind === 'game-picture' && <SiteMark source={source} site={site} />}
            {site}
            {via && ' · via ' + via}
            {d?.kind === 'game-picture' && ' · ' + d.facts[0]} · {name}
            <ArrowUpRight size={14} aria-hidden />
          </footer>
        </>
      ) : layout === 'article' ? (
        <>
          {sourceLine}
          {headline}
          {facts && <strong>{facts}</strong>}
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
          ) : format ? (
            <div className="link-art link-file" aria-hidden>
              {format}
            </div>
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
      <div className="link-tools">
        <CopyLink link={link} fail={(e) => setError(errorText(e))} />
        <button
          className="link-hide"
          aria-label="Hide link preview"
          title="Hide link preview"
          onClick={() => {
            moveFocus.current = true
            setPlay(false)
            setHide(true)
          }}
        >
          <X size={16} aria-hidden />
        </button>
      </div>
      {error && <p role="alert">{error}</p>}
    </aside>
  )
}

function mediaQuery(query: string) {
  const list = typeof window.matchMedia === 'function' ? window.matchMedia(query) : undefined
  return {
    observe(update: () => void) {
      list?.addEventListener('change', update)
      return () => list?.removeEventListener('change', update)
    },
    matches: () => list?.matches ?? false,
  }
}
const compactWindow = mediaQuery('(max-width: 900px)')
// Where a full card is wider than a medium thumbnail. It changes when the
// window moves to another screen.
const denseScreen = mediaQuery('(min-resolution: 1.25dppx)')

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
  const small = useSyncExternalStore(compactWindow.observe, compactWindow.matches)
  const dense = useSyncExternalStore(denseScreen.observe, denseScreen.matches)
  const hidden = useHiddenCards()
  const list = useRef<HTMLDivElement>(null)
  const [buttons] = useState(() => new Map<string, HTMLButtonElement>())
  const [copies, setCopies] = useState<Record<string, Copy | undefined>>({})
  // The image that is open, and the one on a card that opened the viewer.
  const [viewed, view] = useState<{ key: string; from: string } | null>(null)
  const desk = useMemo<Desk>(
    () => ({
      open: (key) => view({ key, from: key }),
      button: (key, node) => {
        if (node) buttons.set(key, node)
        else buttons.delete(key)
      },
      copy: (key, copy) => setCopies((old) => ({ ...old, [key]: copy })),
    }),
    [buttons],
  )

  const rows = cards.flatMap((card, i) => {
    const { preview, href, invite } = card
    const identity = cardIdentity({ server, conversation, message }, card, i)
    const face = cardFace(preview, href, !!invite, i > 0 || (small && cards.length === 3))
    return face ? [{ preview, href, invite, identity, face, hide: hidden.has(identity) }] : []
  })
  // Every image the viewer can show, in the order of the cards.
  const images = rows.flatMap(({ preview, identity, face, hide }) =>
    face.enlarges && !hide
      ? Array.from({ length: face.count }, (_, slot): LinkImage => {
          const photos = face.layout === 'album' ? (preview.details?.count ?? 0) : 0
          return {
            key: `${slot} ${identity}`,
            preview,
            slot,
            alone: face.count === 1,
            title: face.name,
            url: face.url,
            ...(photos > face.count ? { photos } : {}),
          }
        })
      : [],
  )
  const index = images.findIndex((image) => image.key === viewed?.key)
  // Its link was edited out of the message.
  if (viewed && index < 0) view(null)
  const from = viewed?.from
  useEffect(() => {
    if (!from) return
    const chat = list.current?.closest('.chat')
    return () => {
      // Back to the image that was opened. It is gone when the message, its
      // link or the previews went away.
      const button = buttons.get(from)
      if (button) button.focus({ preventScroll: true })
      else focusComposer(chat)
    }
  }, [from, buttons])

  return (
    <>
      <div className="chat-links" ref={list}>
        {rows.map(({ preview, href, invite, identity, face, hide }) => (
          <Card
            key={identity}
            source={{ server, message, preview }}
            link={href}
            face={face}
            invite={invite}
            dense={dense}
            hide={hide}
            setHide={(hide) => hideCard(identity, hide)}
            enlarge={(slot) => {
              const key = `${slot} ${identity}`
              const at = images.findIndex((image) => image.key === key)
              if (at < 0) return
              const place = images.length > 1 ? ` ${at + 1} of ${images.length}` : ''
              return { key, desk, label: `Enlarge image${place}, ${face.name}` }
            }}
          />
        ))}
      </div>
      {viewed && index >= 0 && (
        <LinkViewer
          server={server}
          message={message}
          images={images}
          index={index}
          copy={copies[viewed.key]}
          select={(next) => view({ ...viewed, key: images[next]!.key })}
          close={() => view(null)}
        />
      )}
    </>
  )
}
