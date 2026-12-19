import { useTime } from '../display/time'
import { memo, useCallback, useState, type ReactNode } from 'react'
import Markdown from 'react-markdown'
import remarkGfm from 'remark-gfm'
import rehypeSanitize from 'rehype-sanitize'
import { ArrowUpRight, Megaphone } from 'lucide-react'
import { openChatLink, errorText } from '../chat/api'
import type { ServerView } from '../../lib/generated/ServerView'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import { serverName } from '../../lib/serverName'
import { chats, generalChannel, username, webLink, type Draft } from './model'
import './welcome.css'

// Resolve after Markdown parsing. Only replace text nodes, never code, attributes
// or destinations. Inserted names are plain text even when they contain Markdown.
type Node = { type: string; tagName?: string; children?: Node[]; value?: string }
function personalize(member: string, server: string) {
  return () =>
    function visit(node: Node) {
      if (node.tagName === 'code' || node.tagName === 'pre') return
      if (node.type === 'text' && node.value) {
        node.value = node.value.replace(/\{\{(username|server_name)\}\}/g, (_, key) =>
          key === 'username' ? member : server,
        )
      }
      node.children?.forEach(visit)
    }
}
const allowed = [
  'p',
  'em',
  'strong',
  'del',
  'code',
  'pre',
  'blockquote',
  'ul',
  'ol',
  'li',
  'br',
  'hr',
  'h1',
  'h2',
  'a',
]
// Avoid reparsing the document when other members speak or change status.
const FormattedText = memo(function FormattedText({
  body,
  member,
  server,
  preview,
  external,
}: {
  body: string
  member: string
  server: string
  preview: boolean
  external: (url: string) => void
}) {
  return (
    <div className="welcome-markdown">
      <Markdown
        remarkPlugins={[remarkGfm]}
        rehypePlugins={[rehypeSanitize, personalize(member, server)]}
        skipHtml
        allowedElements={allowed}
        unwrapDisallowed
        urlTransform={webLink}
        components={{
          h1: ({ children }) => <h3>{children}</h3>,
          h2: ({ children }) => <h4>{children}</h4>,
          a: ({ children, href }) =>
            !href ? (
              <>{children}</>
            ) : (
              <a
                href={preview ? undefined : href}
                aria-disabled={preview}
                title={href}
                onClick={(e) => {
                  e.preventDefault()
                  external(href)
                }}
              >
                {children}
              </a>
            ),
        }}
      >
        {body}
      </Markdown>
    </div>
  )
})

export function WelcomeContent({
  page,
  coverImage,
  author,
  server,
  view,
  openChat,
  children,
}: Draft & {
  author: string | null
  server: ServerSummary
  view: ServerView
  openChat?: (id: string) => void
  children?: ReactNode
}) {
  const time = useTime()
  const [error, setError] = useState('')
  const member = username(view)
  const destinations = chats(view)
  const preview = !openChat
  const external = useCallback(
    (url: string) => {
      const target = webLink(url)
      if (!preview && target) void openChatLink(target).catch((e) => setError(errorText(e)))
    },
    [preview],
  )
  const markdown = (body: string) => (
    <FormattedText
      body={body}
      member={member}
      server={server.label}
      preview={preview}
      external={external}
    />
  )
  function render(id: string): ReactNode {
    if (id === 'introduction')
      return (
        <header key={id}>
          {page.cover && coverImage && (
            <img
              className="welcome-cover"
              src={coverImage}
              alt={page.cover.alt.trim() ? page.cover.alt : ''}
            />
          )}
          <h2>Welcome to {serverName(server)}</h2>
          {page.greeting && markdown(page.greeting)}
        </header>
      )
    if (id === 'announcement') {
      const note = page.announcement
      return (
        note && (
          <section className="welcome-note" key={id}>
            <div>
              <Megaphone size={16} />
              {author ? 'Announcement from ' + author : 'Announcement'}
            </div>
            <h3>{note.title}</h3>
            {markdown(note.body)}
          </section>
        )
      )
    }
    if (id === 'shortcuts') {
      const visible = page.shortcuts.flatMap((key) => destinations.filter((c) => c.id === key))
      // Preserve the published order and re-use a matching shortcut in place.
      const general = generalChannel(visible) ?? generalChannel(destinations)
      if (general && !visible.includes(general)) visible.unshift(general)
      return visible.length > 0 ? (
        <section key={id} aria-label="Shortcuts" className="welcome-actions">
          {visible.map((c) => (
            <button
              className={c === general ? 'button primary' : 'button secondary'}
              key={c.id}
              disabled={preview}
              onClick={() => openChat?.(c.id)}
            >
              {c === general ? `Open #${c.name}` : c.kind === 2 ? `#${c.name}` : `${c.name} chat`}
            </button>
          ))}
        </section>
      ) : null
    }
    const block = page.sections[id]
    if (!block) return null
    switch (block.kind) {
      case 'text':
        return <section key={id}>{markdown(block.body)}</section>
      case 'resources':
        return (
          <section key={id} className="welcome-buttons">
            <h3>Resources</h3>
            {block.buttons.map((b, i) => (
              <button
                className="button secondary"
                key={i}
                title={b.url}
                disabled={preview || !webLink(b.url)}
                onClick={() => external(b.url)}
              >
                {b.label}
                <ArrowUpRight size={18} />
              </button>
            ))}
          </section>
        )
      case 'event': {
        const date = new Date(block.startsAtMs)
        if (!Number.isFinite(date.valueOf())) return null
        return (
          <section className="welcome-event" key={id}>
            <div aria-hidden="true">
              <span>{time.month.format(date)}</span>
              {date.getDate()}
            </div>
            <h3>{block.title}</h3>
            <time dateTime={date.toISOString()}>{time.eventLabel(block.startsAtMs)}</time>
            {block.description && <p>{block.description}</p>}
          </section>
        )
      }
    }
  }
  return (
    <article
      aria-label="Server welcome"
      className="welcome-content"
      data-welcome-accent={page.accent}
    >
      {page.order.map(render)}
      {error && <p role="alert">{error}</p>}
      {children}
    </article>
  )
}
