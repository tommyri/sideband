import { Children, memo, useState, type CSSProperties, type ReactNode } from 'react'
import type { BridgeEmojiRef } from '../../lib/generated/BridgeEmojiRef'
import { bindEmoji } from './emojiBindings'
import { withoutCarded } from './cardedLinks'
import { InlineEmoji } from './InlineEmoji'
import type { CustomEmoji } from '../emoji/useEmojiSet'
import Markdown from 'react-markdown'
import remarkGfm from 'remark-gfm'
import rehypeHighlight from 'rehype-highlight'
import rehypeSanitize, { defaultSchema } from 'rehype-sanitize'
import {
  canonicalId,
  parseMessageLink,
  nostrLink,
  safeLink,
  shortcodeRun,
  type ChatMember,
} from './rich-model'
import { openChatLink, errorText } from './api'
import { navigateMessage } from './navigation'

const schema = {
  ...defaultSchema,
  protocols: { ...defaultSchema.protocols, href: ['http', 'https', 'sideband', 'nostr'] },
  attributes: {
    ...defaultSchema.attributes,
    code: [...(defaultSchema.attributes?.code ?? []), ['className', 'hljs', /^language-/]],
    span: [['className', /^hljs-/]],
  },
}
const plugins = [
  [rehypeHighlight, { detect: false }],
  [rehypeSanitize, schema],
] as NonNullable<React.ComponentProps<typeof Markdown>['rehypePlugins']>
function Spoiler({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState(false)
  return (
    <span className="chat-spoiler">
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
        {open ? 'Hide spoiler' : 'Reveal spoiler'}
      </button>
      {open && <span>{children}</span>}
    </span>
  )
}
// Headings and tables keep showing as plain text, but their text is
// decorated like a paragraph's.
const headings = ['h1', 'h2', 'h3', 'h4', 'h5', 'h6'] as const
const tableParts = ['table', 'thead', 'tbody'] as const
export const RichMessage = memo(function RichMessage({
  content,
  members,
  own,
  refs,
  byId,
  carded = '',
}: {
  content: string
  members: Map<string, ChatMember>
  own: string | null
  /** Stored messages always supply this, even when there are no refs. */
  refs?: readonly BridgeEmojiRef[]
  byId?: ReadonlyMap<string, CustomEmoji>
  /** The links that a card stands in for, with a space between them. */
  carded?: string
}) {
  const [error, setError] = useState('')
  const open = (url: string) => {
    setError('')
    if (parseMessageLink(url)) {
      try {
        navigateMessage(url)
      } catch (e) {
        setError(errorText(e))
      }
    } else void openChatLink(url).catch((e) => setError(errorText(e)))
  }
  const text = (value: string): ReactNode[] => {
    const result: ReactNode[] = []
    let end = 0
    for (const match of value.matchAll(
      /<@([0-9a-z]{26})>|@everyone|((?::[a-z0-9_+-]+:)+)|sideband:\/\/message\/[^\s<>]+|\bnostr:[a-z0-9]+/gi,
    )) {
      const index = match.index
      const raw = match[0]
      const native = nostrLink(raw)
      result.push(value.slice(end, index))
      end = index + raw.length
      const id = match[1] ? canonicalId(match[1]) : null
      const member = id ? members.get(id) : undefined
      const everyone =
        raw === '@everyone' &&
        !/[a-z0-9]/i.test(value[index - 1] ?? '') &&
        !/[a-z0-9]/i.test(value[end] ?? '')
      if (member || everyone)
        result.push(
          <mark
            key={index}
            className={everyone || id === own ? 'chat-mention own' : 'chat-mention'}
            title={member ? `@${member.username}` : undefined}
          >
            {member ? `@${member.displayName || member.username}` : '@everyone'}
          </mark>,
        )
      else if (match[2]) result.push(shortcodeRun(value, index, raw))
      else if (native)
        result.push(
          <a
            key={index}
            href={native}
            title={native}
            onClick={(e) => {
              e.preventDefault()
              open(native)
            }}
          >
            {raw}
          </a>,
        )
      else if (parseMessageLink(raw))
        result.push(
          <button key={index} className="chat-inline-link" onClick={() => open(raw)}>
            Open message
          </button>,
        )
      else result.push(raw)
    }
    result.push(value.slice(end))
    return result
  }
  const addedBy = (user: string) => {
    const id = canonicalId(user) ?? user
    if (own && id === (canonicalId(own) ?? own)) return 'Added by you'
    const member = members.get(id)
    return member ? `Added by ${member.displayName || member.username}` : null
  }
  const decorate = (children: ReactNode) => {
    const out: ReactNode[] = []
    let hidden: ReactNode[] | null = null
    for (const child of Children.toArray(children)) {
      if (typeof child !== 'string') {
        ;(hidden ?? out).push(child)
        continue
      }
      const parts = child.split('||')
      for (const [i, part] of parts.entries()) {
        if (i > 0) {
          if (hidden) {
            out.push(<Spoiler key={`spoiler-${out.length}`}>{hidden}</Spoiler>)
            hidden = null
          } else hidden = []
        }
        ;(hidden ?? out).push(...text(part))
      }
    }
    if (hidden) out.push('||', ...hidden)
    return out
  }
  return (
    <div className="chat-rich">
      <Markdown
        remarkPlugins={[remarkGfm]}
        rehypePlugins={
          [
            ...plugins,
            ...(refs?.length ? [bindEmoji(content, refs)] : []),
            ...(carded ? [withoutCarded(carded)] : []),
          ] as typeof plugins
        }
        skipHtml
        allowedElements={[
          'p',
          'strong',
          'em',
          'del',
          'code',
          'pre',
          'blockquote',
          'a',
          'br',
          'ul',
          'ol',
          'li',
          'hr',
          'span',
          'img',
          ...headings,
          ...tableParts,
          'tr',
          'th',
          'td',
        ]}
        unwrapDisallowed
        urlTransform={safeLink}
        components={{
          span: ({ node, children, ...props }) => {
            const index = node?.properties['data-emoji-ref']
            if (index === undefined) return <span {...props}>{children}</span>
            const ref = refs?.[Number(index)]
            const custom = ref?.emojiId ? byId?.get(ref.emojiId) : undefined
            return custom && ref ? (
              <InlineEmoji
                emoji={custom}
                text={content.slice(ref.start, ref.start + ref.length)}
                addedBy={addedBy(custom.createdBy)}
              />
            ) : (
              <>{children}</>
            )
          },
          p: ({ node, children }) => {
            const linksOnly = node?.children.every(
              (child) =>
                (child.type === 'element' && child.tagName === 'a') ||
                (child.type === 'text' && (!child.value.trim() || !!nostrLink(child.value.trim()))),
            )
            return <p className={linksOnly ? 'chat-url-line' : undefined}>{decorate(children)}</p>
          },
          strong: ({ children }) => <strong>{decorate(children)}</strong>,
          em: ({ children }) => <em>{decorate(children)}</em>,
          del: ({ children }) => <del>{decorate(children)}</del>,
          li: ({ children }) => <li>{decorate(children)}</li>,
          // Numbers hang to the left of the text, so long ones need more room.
          ol: ({ node, children, start = 1 }) => {
            const items = node?.children.filter((child) => child.type === 'element').length ?? 1
            const digits = String(start + items - 1).length
            return (
              <ol start={start} style={{ '--digits': digits } as CSSProperties}>
                {children}
              </ol>
            )
          },
          a: ({ children, href }) =>
            href ? (
              <a
                href={href}
                title={href}
                onClick={(e) => {
                  e.preventDefault()
                  open(href)
                }}
              >
                {children}
              </a>
            ) : (
              <span>{children}</span>
            ),
          img: ({ alt }) => <span>[Image: {alt || 'image'}]</span>,
          ...Object.fromEntries(
            headings.map((tag) => [
              tag,
              ({ children }: { children?: ReactNode }) => <>{decorate(children)}</>,
            ]),
          ),
          // Whitespace between cells and rows is dropped inside table parts,
          // so each cell and row ends with the line break it had before.
          ...Object.fromEntries(
            tableParts.map((tag) => [
              tag,
              ({ children }: { children?: ReactNode }) => <>{children}</>,
            ]),
          ),
          tr: ({ children }) => (
            <>
              {children}
              {'\n'}
            </>
          ),
          th: ({ children }) => (
            <>
              {decorate(children)}
              {'\n'}
            </>
          ),
          td: ({ children }) => (
            <>
              {decorate(children)}
              {'\n'}
            </>
          ),
        }}
      >
        {content}
      </Markdown>
      {error && <p role="alert">{error}</p>}
    </div>
  )
})
