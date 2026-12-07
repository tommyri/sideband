import { CaseSensitive, Paperclip, Reply, SendHorizontal, X } from 'lucide-react'
import { ActionMenu } from '../../components/ActionMenu'
import { useUploads } from './useUploads'
import { fileSize } from './attachments'
import {
  draftNonce,
  clearDraftNonce,
  markReplyUnavailable,
  readDraftText,
  updateDraft,
  useChatDraft,
  type ReplyDraft,
} from './navigation'
import { completeOptions, completionAt, wrapSelection, type ChatMember } from './rich-model'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
import { sendMessage } from '../../lib/api'
import { chatAction, errorText, replyIsMissing, notifyTyping } from './api'
import { useEmojiSet } from '../emoji/useEmojiSet'
import { useAppStore } from '../../store/app-store'
import { serverName } from '../../lib/serverName'

export function Composer({
  server,
  channel,
  disabled,
  offline = false,
  target,
  cancel,
  sent,
  members = [],
  editLast,
  draftIdentity = JSON.stringify([server, channel]),
  canAttach = false,
}: {
  server: string
  channel: string
  disabled: boolean
  offline?: boolean
  target: { kind: 'edit'; message: BridgeMessage } | { kind: 'reply'; message: ReplyDraft } | null
  cancel: () => void
  sent: () => void
  members?: ChatMember[]
  editLast?: () => void
  canAttach?: boolean
  draftIdentity?: string
}) {
  const uploads = useUploads(draftIdentity, server, channel)
  const fileInput = useRef<HTMLInputElement>(null)
  const [editText, setEditText] = useState(target?.kind === 'edit' ? target.message.content : '')
  const saved = useChatDraft(draftIdentity, (draft) => draft)
  const draft = target?.kind === 'edit' ? editText : saved.text
  const busy = saved.sending
  const unavailable = target?.kind === 'reply' && target.message.deleted
  const [error, setError] = useState('')
  const input = useRef<HTMLTextAreaElement>(null)
  // Older webviews need an explicit height when the text wraps or the pane resizes.
  useLayoutEffect(() => {
    const field = input.current
    if (!field || globalThis.CSS?.supports('field-sizing', 'content')) return
    const fit = () => {
      field.style.height = 'auto'
      field.style.height = `${field.scrollHeight + field.offsetHeight - field.clientHeight}px`
    }
    fit()
    if (typeof ResizeObserver === 'undefined') return
    let width = field.clientWidth
    const observer = new ResizeObserver(() => {
      if (width !== field.clientWidth) {
        width = field.clientWidth
        fit()
      }
    })
    observer.observe(field)
    return () => observer.disconnect()
  }, [draft])
  const [cursor, setCursor] = useState(draft.length)
  const [activeOption, setActiveOption] = useState(0)
  const [dismissed, setDismissed] = useState(false)
  const completion = completionAt(draft, cursor)
  const customEmoji = useEmojiSet(server).list
  const summary = useAppStore((s) => s.servers.find((item) => item.id === server))
  const options =
    !dismissed && !disabled && !busy && completion
      ? completeOptions(completion.kind, completion.query, members, customEmoji)
      : []
  const emojiList = completion?.kind === ':'
  const change = (value: string, position: number) => {
    if (target?.kind === 'edit') setEditText(value)
    else updateDraft(draftIdentity, { text: value })
    setCursor(position)
    setDismissed(false)
    setActiveOption(0)
    if (value.trim() && !offline && !disabled && target?.kind !== 'edit')
      notifyTyping(server, channel)
  }
  const insertTrigger = (trigger: string) => {
    const start = input.current?.selectionStart ?? cursor
    const end = input.current?.selectionEnd ?? cursor
    const token = (start > 0 && !/\s/.test(draft[start - 1]!) ? ' ' : '') + trigger
    if (draft.length + token.length > 4000) return
    change(draft.slice(0, start) + token + draft.slice(end), start + token.length)
    requestAnimationFrame(() => {
      input.current?.focus()
      input.current?.setSelectionRange(start + token.length, start + token.length)
    })
  }

  const selectOption = (index: number) => {
    const option = options[index]
    if (!option || !completion) return
    const value = draft.slice(0, completion.start) + option.value + draft.slice(completion.end)
    if (value.length > 4000) return
    const position = completion.start + option.value.length
    change(value, position)
    setDismissed(true)
    requestAnimationFrame(() => {
      input.current?.focus()
      input.current?.setSelectionRange(position, position)
    })
  }
  const format = (marker: string) => {
    const element = input.current
    if (!element) return
    const next = wrapSelection(draft, element.selectionStart, element.selectionEnd, marker)
    if (next.value.length > 4000) return
    change(next.value, next.end)
    requestAnimationFrame(() => {
      element.focus()
      element.setSelectionRange(next.start, next.end)
    })
  }
  useEffect(() => {
    input.current?.focus()
  }, [])
  // Keep the same nonce when retrying an unchanged draft after an uncertain ack.
  const cannotSend =
    busy ||
    disabled ||
    offline ||
    unavailable ||
    (!draft.trim() && !uploads.items.length) ||
    (target?.kind !== 'edit' && (!uploads.ready || (uploads.items.length > 0 && !canAttach)))
  // The box stays editable while a send is in flight, so guard against a second
  // Enter before React re-renders with `busy`.
  const inFlight = useRef(false)
  const submit = async () => {
    if (cannotSend || inFlight.current) return
    inFlight.current = true
    const sentText = draft
    updateDraft(draftIdentity, { sending: true })
    setError('')
    try {
      if (target?.kind === 'edit') {
        await chatAction(server, { kind: 'edit', message: target.message.id, content: draft })
      } else {
        const identity = JSON.stringify([
          draft,
          target?.message.id ?? null,
          uploads.items.map((i) => i.id),
        ])
        await sendMessage({
          serverId: server,
          channelId: channel,
          content: draft,
          replyTo: target?.message.id ?? null,
          attachmentIds: uploads.items.map((i) => i.id!),
          nonce: draftNonce(draftIdentity, identity),
        })
      }
      setDismissed(true)
      if (target?.kind !== 'edit') {
        // Keep anything typed after the sent text while the send was in flight.
        const now = readDraftText(draftIdentity)
        const rest = now.startsWith(sentText)
          ? now.slice(sentText.length).replace(/^\r?\n/, '')
          : now
        updateDraft(draftIdentity, { text: rest, reply: null })
        setCursor(rest.length)
        uploads.clear()
      } else setCursor(0)
      clearDraftNonce(draftIdentity)
      cancel()
      sent()
    } catch (e) {
      // A deletion can race Send before a new chat snapshot arrives.
      // Only a definitive lookup clears the displayed parent information.
      if (
        target?.kind === 'reply' &&
        e &&
        typeof e === 'object' &&
        'code' in e &&
        String(e.code).startsWith('server_') &&
        (await replyIsMissing(server, channel, target.message.id))
      ) {
        markReplyUnavailable(draftIdentity, target.message.id)
        return
      }
      setError(errorText(e))
    } finally {
      inFlight.current = false
      updateDraft(draftIdentity, { sending: false })
    }
  }
  const addFiles = (files: File[]) => {
    if (!canAttach || offline || disabled || busy || target?.kind === 'edit') return
    try {
      uploads.add(files)
      setError('')
    } catch (e) {
      setError(errorText(e))
    }
  }
  return (
    <form
      className="chat-composer"
      onDragOver={(e) => {
        if (e.dataTransfer.types.includes('Files')) e.preventDefault()
      }}
      onDrop={(e) => {
        if (e.dataTransfer.files.length) {
          e.preventDefault()
          addFiles(Array.from(e.dataTransfer.files))
        }
      }}
      onPaste={(e) => {
        if (e.clipboardData.files.length) {
          e.preventDefault()
          addFiles(Array.from(e.clipboardData.files))
        }
      }}
      onSubmit={(e) => {
        e.preventDefault()
        void submit()
      }}
    >
      {unavailable && (
        <div className="chat-target unavailable">
          <Reply size={16} aria-hidden="true" />
          <span role="status" id={`reply-notice-${channel}`}>
            The original message is unavailable.
          </span>
          <button
            type="button"
            className="button secondary"
            disabled={busy}
            onClick={() => {
              cancel()
              setError('')
              input.current?.focus()
            }}
          >
            Continue as new message
          </button>
        </div>
      )}
      {target && !unavailable && (
        <div className="chat-target">
          {target.kind === 'reply' && <Reply size={16} aria-hidden="true" />}
          <span className="target-label">
            {target.kind === 'edit'
              ? 'Editing message'
              : `Replying to ${target.message.authorName ?? 'Unknown author'}`}
          </span>
          {target.kind === 'reply' && (
            <span className="target-excerpt">{target.message.content}</span>
          )}
          <button
            type="button"
            className="icon-button"
            aria-label={target.kind === 'reply' ? 'Cancel reply' : 'Cancel edit'}
            disabled={busy}
            onClick={cancel}
          >
            <X size={17} />
          </button>
        </div>
      )}
      {target?.kind !== 'edit' && uploads.items.length > 0 && (
        <ul className="chat-upload-list" aria-label="Attachments to send">
          {uploads.items.map((item) => (
            <li key={item.key}>
              <span>
                {item.file.name} · {fileSize(item.file.size)} ·{' '}
                {item.status === 'ready'
                  ? 'Ready'
                  : item.status === 'reading'
                    ? 'Preparing…'
                    : item.status === 'uploading'
                      ? 'Uploading…'
                      : item.error}
              </span>
              {(item.status === 'reading' || item.status === 'uploading') && (
                <progress aria-label={`Uploading ${item.file.name}`} />
              )}
              {item.status === 'error' && (
                <button
                  type="button"
                  disabled={busy || offline || disabled || !canAttach}
                  onClick={() => uploads.retry(item.key)}
                >
                  Retry upload
                </button>
              )}
              <button type="button" disabled={busy} onClick={() => uploads.remove(item.key)}>
                {item.status === 'uploading' || item.status === 'reading'
                  ? 'Cancel upload'
                  : 'Remove attachment'}
              </button>
            </li>
          ))}
        </ul>
      )}
      <input
        type="file"
        multiple
        ref={fileInput}
        hidden
        aria-label="Attach files"
        onChange={(e) => {
          addFiles(Array.from(e.target.files ?? []))
          e.target.value = ''
        }}
      />
      <div className="chat-format-tools">
        <button
          type="button"
          className="compose-tool"
          aria-label="Attach"
          disabled={offline || disabled || busy || !canAttach || target?.kind === 'edit'}
          title="Attach files (up to 25 MiB each)"
          onClick={() => fileInput.current?.click()}
        >
          <Paperclip size={18} />
        </button>
        <ActionMenu
          className="compose-tool"
          label="Message formatting"
          disabled={disabled || busy}
          actions={[
            { label: 'Bold', onSelect: () => format('**') },
            { label: 'Italic', onSelect: () => format('*') },
            { label: 'Code', onSelect: () => format('`') },
            { label: 'Mention', onSelect: () => insertTrigger('@') },
            { label: 'Emoji', onSelect: () => insertTrigger(':') },
          ]}
        >
          <CaseSensitive size={20} />
        </ActionMenu>
      </div>
      {options.length > 0 && (
        <div className="chat-completions">
          {emojiList && (
            <span className="chat-completions-heading" id={`completion-${channel}-heading`}>
              Emoji matching :{draft.slice(completion.start + 1, completion.end)}
            </span>
          )}
          <div
            role="listbox"
            id={`completion-${channel}`}
            aria-label={emojiList ? undefined : 'Message completions'}
            aria-labelledby={emojiList ? `completion-${channel}-heading` : undefined}
          >
            {options.map((option, index) => (
              <button
                type="button"
                role="option"
                className={option.name === undefined ? undefined : 'completion-emoji-row'}
                aria-selected={index === activeOption}
                aria-label={
                  option.custom && summary
                    ? `:${option.name}:, ${serverName(summary)}`
                    : option.name !== undefined
                      ? `:${option.name}:`
                      : undefined
                }
                id={`completion-${channel}-${index}`}
                tabIndex={-1}
                key={option.value}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => selectOption(index)}
              >
                {option.name === undefined ? (
                  option.label
                ) : (
                  <>
                    {option.custom ? (
                      <img
                        className="completion-emoji"
                        src={option.custom.image}
                        alt=""
                        width={22}
                        height={22}
                      />
                    ) : (
                      <span className="completion-emoji" aria-hidden="true">
                        {option.glyph}
                      </span>
                    )}
                    <span className="completion-name">:{option.name}:</span>
                    {option.custom && summary && (
                      <span className="completion-server">{serverName(summary)}</span>
                    )}
                  </>
                )}
              </button>
            ))}
          </div>
        </div>
      )}
      <label className="sr-only" htmlFor={`compose-${channel}`}>
        Message
      </label>
      <textarea
        id={`compose-${channel}`}
        ref={input}
        value={draft}
        aria-autocomplete="list"
        aria-controls={options.length ? `completion-${channel}` : undefined}
        aria-activedescendant={options.length ? `completion-${channel}-${activeOption}` : undefined}
        onSelect={(e) => setCursor(e.currentTarget.selectionStart)}
        rows={1}
        aria-describedby={unavailable ? `reply-notice-${channel}` : `compose-hint-${channel}`}
        maxLength={4000}
        // Not disabled while sending: a disabled field loses focus and drops keystrokes.
        disabled={disabled}
        aria-busy={busy}
        placeholder={disabled ? 'You cannot send messages right now' : 'Write a message…'}
        onChange={(e) => change(e.target.value, e.target.selectionStart)}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return
          if ((e.ctrlKey || e.metaKey) && ['b', 'i', 'e'].includes(e.key.toLowerCase())) {
            e.preventDefault()
            format(e.key.toLowerCase() === 'b' ? '**' : e.key.toLowerCase() === 'i' ? '*' : '`')
            return
          }
          if (options.length) {
            if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
              e.preventDefault()
              setActiveOption(
                (old) => (old + (e.key === 'ArrowDown' ? 1 : options.length - 1)) % options.length,
              )
              return
            }
            if ((e.key === 'Enter' || e.key === 'Tab') && !e.shiftKey) {
              e.preventDefault()
              selectOption(activeOption)
              return
            }
            if (e.key === 'Escape') {
              e.preventDefault()
              setDismissed(true)
              return
            }
          }
          if (e.key === 'ArrowUp' && !draft && !target && editLast) {
            e.preventDefault()
            editLast()
            return
          }
          if (e.key === 'Enter' && !e.shiftKey) {
            e.preventDefault()
            void submit()
          }
          if (e.key === 'Escape' && target && !busy && !unavailable) cancel()
        }}
      />
      <span className="sr-only" id={`compose-hint-${channel}`}>
        Enter to send · Shift + Enter for a new line
      </span>
      <button type="submit" className="button primary chat-send" disabled={cannotSend}>
        <SendHorizontal size={16} aria-hidden="true" />{' '}
        {busy ? 'Sending…' : target?.kind === 'edit' ? 'Save edit' : 'Send'}
      </button>
      {error && <p role="alert">{error} Your message is still here; retry when ready.</p>}
    </form>
  )
}
