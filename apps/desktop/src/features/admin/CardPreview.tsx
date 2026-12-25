import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type RefObject,
} from 'react'
import { ChevronLeft } from 'lucide-react'
import type { PostPreview } from '../../lib/generated/PostPreview'
import type { ServerView } from '../../lib/generated/ServerView'
import type { WebhookView } from '../../lib/generated/WebhookView'
import { useAppStore } from '../../store/app-store'
import { AppCard } from '../chat/AppCard'
import { errorText } from '../chat/api'
import { previewImage } from '../chat/attachments'
import { iconTone } from '../chat/model'
import { RichMessage } from '../chat/RichMessage'
import { TopicPreview } from '../topics/TopicStrip'
import { AdminSurface } from '../settings/AdminSurface'
import { closeSettings } from '../settings/navigation'
import { useVoiceStore } from '../voice/store'
import { examplePost, noteText, placeNotes } from './post-notes'
import { previewPost, testPost } from './webhooks'
import './admin.css'
import './card-preview.css'

type Outcome = 'sent' | 'unsure' | null
/**
 * One webhook's post, kept while the administration window is open. It outlives
 * this component, which goes away with its section.
 */
export type PostDraft = { row: WebhookView; text: string; saved: string; outcome: Outcome }
type Shown = Extract<PostPreview, { kind: 'shown' }>
type Answer = { text: string; result: PostPreview }
const schemes = ['dark', 'light'] as const
const views = ['post', 'card'] as const

const CHECK_DELAY_MS = 400

export function CardPreview({
  server,
  view,
  connected,
  draft,
  update,
  held,
  back,
  close,
}: {
  server: string
  view: ServerView
  /** Offline the post stays, read-only. It is checked again after reconnecting. */
  connected: boolean
  draft: PostDraft
  update: (change: Partial<PostDraft>) => void
  /** What the list of webhooks would lose if the window closed. */
  held: { dirty: boolean; secret: boolean }
  back: () => void
  close: () => void
}) {
  const { row, text, saved, outcome } = draft
  const [answer, setAnswer] = useState<Answer | null>(null)
  const [shown, setShown] = useState<Shown | null>(null)
  const [error, setError] = useState('')
  const [copied, setCopied] = useState(false)
  const [sending, setSending] = useState(false)
  const [scheme, setScheme] = useState<(typeof schemes)[number]>(() =>
    document.documentElement.dataset.theme === 'light' ? 'light' : 'dark',
  )
  const [side, setSide] = useState<(typeof views)[number]>('post')
  const heading = useRef<HTMLHeadingElement>(null)
  const editor = useRef<HTMLTextAreaElement>(null)
  const drawn = useRef('')
  const notice = useId()
  const empty = !text.trim()
  const attempt = useRef(0)
  // The answer may never come. The outcome already says that the test may have
  // been sent, and nothing more can be sent before the post is checked again.
  if (!connected && sending) setSending(false)
  if (!connected && answer) setAnswer(null)

  useLayoutEffect(() => heading.current?.focus({ preventScroll: true }), [])
  useEffect(() => {
    if (!connected || !text.trim()) return
    let stale = false
    const timer = window.setTimeout(() => {
      previewPost(server, row.id, text).then(
        (result) => {
          if (stale) return
          setAnswer({ text, result })
          setError('')
          if (result.kind !== 'shown') return
          drawn.current = text
          setShown(result)
        },
        (e) => {
          if (!stale) setError(errorText(e))
        },
      )
    }, CHECK_DELAY_MS)
    return () => {
      stale = true
      window.clearTimeout(timer)
    }
  }, [server, connected, row.id, text])

  const change = (next: string) => {
    attempt.current++
    update({ text: next, outcome: null })
    setCopied(false)
    setError('')
  }
  const picture = useCallback(
    (signal: AbortSignal, index: number) =>
      previewImage(signal, server, { webhook: row.id, post: drawn.current, picture: index }),
    [server, row.id],
  )

  const result = empty ? undefined : answer?.result
  const problems = useMemo(
    () =>
      answer?.result.kind === 'problems' ? placeNotes(answer.text, answer.result.problems) : [],
    [answer],
  )
  const changes = useMemo(
    () => (answer?.result.kind === 'shown' ? placeNotes(answer.text, answer.result.changes) : []),
    [answer],
  )
  const wrong = result?.kind === 'problems'
  const ready = connected && answer?.text === text && result?.kind === 'shown' && !sending
  const channel = view.channels.find((item) => item.id === row.channelId)

  const send = async () => {
    if (!ready) return
    const id = ++attempt.current
    setSending(true)
    setCopied(false)
    setError('')
    // Until there is an answer, the test may have been posted. That still
    // holds if the connection drops and takes this component with it.
    update({ saved: text, outcome: 'unsure' })
    try {
      const outcome = await testPost(server, row.id, text)
      if (id !== attempt.current) return
      update({ outcome })
    } catch (e) {
      if (id !== attempt.current) return
      update({ outcome: null })
      setError(`The test wasn’t sent. ${errorText(e)}`)
    }
    setSending(false)
  }
  const copy = async () => {
    setError('')
    try {
      await navigator.clipboard.writeText(text)
      update({ saved: text })
      setCopied(true)
    } catch {
      setError('Clipboard access failed. Select the post and copy it yourself.')
    }
  }
  const open = () => {
    if (!channel) return
    useAppStore.getState().selectServer(server)
    useVoiceStore.getState().select(server, channel.id)
    closeSettings()
    close()
  }
  const useExample = () => {
    const field = editor.current
    field?.focus()
    field?.select()
    // Keeps what was there one Undo away.
    if (!document.execCommand?.('insertText', false, examplePost)) change(examplePost)
  }

  const place = channel ? `#${channel.name}` : 'the channel'
  const [words, tone] = sending
    ? ['Sending the test…', undefined]
    : error
      ? [error, 'alert']
      : outcome === 'sent'
        ? [`Test sent to ${place}.`, 'good']
        : outcome === 'unsure'
          ? ['The connection dropped. The test may have been sent.', 'alert']
          : wrong
            ? [noteText(problems, 'problem'), 'alert']
            : copied
              ? ['Post copied.', 'good']
              : ['Nothing is sent while you edit.', undefined]

  return (
    <AdminSurface
      title="Preview a card"
      className="admin-dialog card-preview"
      close={close}
      busy={sending}
      dirty={held.dirty || (!empty && text !== saved && text !== examplePost)}
      secret={held.secret}
      waiting={!connected}
      told
    >
      <button type="button" className="card-preview-link" disabled={sending} onClick={back}>
        <ChevronLeft size={14} aria-hidden="true" />
        Webhooks
      </button>
      <div className="card-preview-heading">
        <h2 ref={heading} tabIndex={-1}>
          Preview a card
        </h2>
        <Switch
          className="card-preview-sides"
          label="Post or card"
          options={views}
          value={side}
          change={setSide}
        />
      </div>
      <p className="card-preview-about">
        Paste a post to see it the way members will. Only you can see this.
      </p>
      <div className="card-preview-panes" data-side={side}>
        <section aria-label="Post">
          <header>
            <h3>Post</h3>
            <button
              type="button"
              className="card-preview-link"
              disabled={sending || !connected}
              onClick={useExample}
            >
              Use an example
            </button>
          </header>
          <PostEditor
            field={editor}
            value={text}
            change={change}
            locked={sending || !connected}
            wrong={wrong ? problems.map(({ line }) => line) : null}
            describedBy={notice}
          />
        </section>
        <section aria-label="Card">
          <header>
            <h3>Card</h3>
            <Switch label="Dark or light" options={schemes} value={scheme} change={setScheme} />
          </header>
          <div className="card-preview-shown" data-scheme={scheme}>
            {empty || !shown ? (
              <p>
                {empty
                  ? 'Your card shows here.'
                  : wrong
                    ? 'The card shows here when the post works.'
                    : ''}
              </p>
            ) : (
              <>
                {wrong && <p>This is the last version that worked.</p>}
                <Message {...{ server, view, shown, picture }} id={row.id} old={wrong} />
              </>
            )}
          </div>
        </section>
      </div>
      <footer>
        <div id={notice} role="status" data-tone={tone}>
          {words}
          {!tone && !sending && !empty && changes.length > 0 && (
            <span>{noteText(changes, 'change')}</span>
          )}
          {outcome && !error && channel && (
            <button type="button" className="card-preview-link" onClick={open}>
              Open {place}
            </button>
          )}
        </div>
        <button
          type="button"
          className="button secondary card-preview-copy"
          disabled={!ready}
          onClick={() => void copy()}
        >
          Copy post
        </button>
        <button
          type="button"
          className="button secondary card-preview-send"
          disabled={!ready}
          title={`Send a test to ${place}`}
          onClick={() => void send()}
        >
          Send a test to {place}
        </button>
      </footer>
    </AdminSurface>
  )
}

function Switch<T extends string>({
  className = '',
  label,
  options,
  value,
  change,
}: {
  className?: string
  label: string
  options: readonly T[]
  value: T
  change: (value: T) => void
}) {
  return (
    <div className={`card-preview-switch ${className}`} role="group" aria-label={label}>
      {options.map((option) => (
        <button
          key={option}
          type="button"
          aria-pressed={option === value}
          onClick={() => change(option)}
        >
          {option.charAt(0).toUpperCase() + option.slice(1)}
        </button>
      ))}
    </div>
  )
}

/** The post as chat draws it. */
function Message({
  server,
  view,
  id,
  shown,
  old,
  picture,
}: {
  server: string
  view: ServerView
  id: string
  shown: Shown
  old: boolean
  picture: (signal: AbortSignal, index: number) => ReturnType<typeof previewImage>
}) {
  const members = useMemo(() => new Map(view.members.map((m) => [m.id, m])), [view.members])
  const { name, content, card, topic, group } = shown
  return (
    <article className="chat-message" data-old={old || undefined}>
      <div className="message-content">
        <span className="message-avatar" aria-hidden="true" data-app data-tone={iconTone(name)}>
          {Array.from(name.trim())[0]?.toLocaleUpperCase()}
        </span>
        <header>
          <strong>{name}</strong>
          <span className="app-tag">APP</span>
          <time>Now</time>
        </header>
        {card.length ? (
          <AppCard
            server={server}
            message={`preview:${id}`}
            author={name}
            parts={card}
            picture={picture}
            group={group}
          >
            {topic && <TopicPreview name={topic} />}
          </AppCard>
        ) : (
          <>
            <div className="chat-body">
              <RichMessage content={content} members={members} own={view.ownUserId} />
            </div>
            {topic && <TopicPreview name={topic} />}
          </>
        )}
      </div>
    </article>
  )
}

/**
 * A text field with line numbers. A copy of the text behind it wraps the same
 * way, which puts each number and the coloured lines beside the right text.
 */
function PostEditor({
  field,
  value,
  change,
  locked,
  wrong,
  describedBy,
}: {
  field: RefObject<HTMLTextAreaElement | null>
  value: string
  change: (value: string) => void
  locked: boolean
  /** Lines with a problem. `null` when there is none. */
  wrong: (number | null)[] | null
  describedBy: string
}) {
  return (
    <div className="post-editor" data-wrong={wrong ? '' : undefined}>
      <div>
        <div className="post-lines" aria-hidden="true">
          {value.split('\n').map((line, index) => (
            <div key={index} data-wrong={wrong?.includes(index + 1) ? '' : undefined}>
              <span>{index + 1}</span>
              {line || '\u200b'}
            </div>
          ))}
        </div>
        <textarea
          ref={field}
          aria-label="Post"
          aria-invalid={!!wrong}
          aria-describedby={describedBy}
          autoCapitalize="off"
          autoComplete="off"
          autoCorrect="off"
          spellCheck={false}
          placeholder="Paste a post here"
          readOnly={locked}
          value={value}
          onChange={(event) => change(event.target.value)}
        />
      </div>
    </div>
  )
}
