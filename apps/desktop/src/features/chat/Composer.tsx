import { DraftLinks } from './LinkCards'
import { previewLinks, suppressLinks } from './link-model'
import { GifPicker } from './GifPicker'
import { GifMedia } from './GifMedia'
import { CaseSensitive, Paperclip, Reply, SendHorizontal, X } from 'lucide-react'
import { ActionMenu } from '../../components/ActionMenu'
import { useUploads } from './useUploads'
import { UploadList } from './UploadList'
import {
  draftNonce,
  clearDraftNonce,
  markReplyUnavailable,
  readDraftText,
  readSelections,
  updateDraft,
  useChatDraft,
  type ReplyDraft,
} from './navigation'
import { completeOptions, completionAt, wrapSelection, type ChatMember } from './rich-model'
import { type ReactNode, type RefObject, useEffect, useRef, useState } from 'react'
import { DraftField, type DraftInput } from './DraftField'
import type { BridgeAbout } from '../../lib/generated/BridgeAbout'
import type { BridgeEmojiRef } from '../../lib/generated/BridgeEmojiRef'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
import { refreshEmojiSet } from '../emoji/emojiSets'
import { editRevision, keepNewerEdit, updateEdit, useEditText } from './edits'
import { trackEmoji } from './emojiBindings'
import { sendMessage } from '../../lib/api'
import { chatAction, errorText, replyIsMissing, notifyTyping } from './api'
import { useEmojiSet } from '../emoji/useEmojiSet'
import { useAppStore } from '../../store/app-store'
import { serverName } from '../../lib/serverName'
import { EmojiCompletions, EmojiCompletionsNotice } from './EmojiCompletions'
import { ComposerEmojiTool } from '../emoji/picker/ComposerEmojiTool'
import { insertAt, type EmojiChoice } from '../emoji/picker/model'
import { useDefaultSkinTone } from '../emoji/picker/preferences'
import { useVoiceStore } from '../voice/store'

type Props = {
  server: string
  channel: string
  disabled: boolean
  offline?: boolean
  postingBlocked?: boolean
  onServerRefusal?: () => void
  target: { kind: 'edit'; message: BridgeMessage } | { kind: 'reply'; message: ReplyDraft } | null
  cancel: () => void
  sent: () => void
  members?: ChatMember[]
  editLast?: () => void
  canAttach?: boolean
  draftIdentity?: string
  drawAbout?: (about: BridgeAbout) => ReactNode
  write?: string
}

/** Holds the uploads of the new message, so that they keep running while the
 * message box is replaced to edit another message. */
export function Composer(props: Props) {
  const { server, channel, target } = props
  const draftIdentity = props.draftIdentity ?? JSON.stringify([server, channel])
  const uploads = useUploads(draftIdentity, server, channel)
  const opened = useRef(false)
  // Runs after the effects of the first message box.
  useEffect(() => {
    opened.current = true
  }, [])
  return (
    <MessageBox
      {...props}
      key={target?.kind === 'edit' ? `${target.message.id}:${target.message.editedAt}` : 'new'}
      draftIdentity={draftIdentity}
      uploads={uploads}
      opened={opened}
    />
  )
}

function MessageBox({
  server,
  channel,
  disabled,
  offline = false,
  postingBlocked = false,
  onServerRefusal,
  target,
  cancel,
  sent,
  members = [],
  editLast,
  draftIdentity,
  canAttach = false,
  uploads,
  opened,
  drawAbout,
  write,
}: Props & {
  draftIdentity: string
  uploads: ReturnType<typeof useUploads>
  opened: RefObject<boolean>
}) {
  const fileInput = useRef<HTMLInputElement>(null)
  const edited = target?.kind === 'edit' ? target.message : undefined
  const edit = useEditText(draftIdentity, edited?.id)
  const saved = useChatDraft(draftIdentity, (draft) => draft)
  const draft = edited ? (edit?.text ?? edited.content) : saved.text
  const gif = target?.kind === 'edit' ? null : saved.gif
  const about = target?.kind === 'edit' ? null : saved.about
  const busy = saved.sending
  const removed = saved.removedLinks ?? []
  const unavailable = target?.kind === 'reply' && target.message.deleted
  const [error, setError] = useState('')
  const input = useRef<DraftInput>(null)
  const [cursor, setCursor] = useState(draft.length)
  // The row chosen with the arrow keys.
  const [chosenOption, setChosenOption] = useState<number | null>(null)
  const [dismissed, setDismissed] = useState(false)
  const completion = completionAt(draft, cursor)
  const catalog = useEmojiSet(server)
  const customEmoji = catalog.list
  const selections = (edited ? (edit?.selections ?? edited.emojiRefs) : saved.selections) ?? []
  const summary = useAppStore((s) => s.servers.find((item) => item.id === server))
  // The member's default skin tone on this server, as the picker reads it.
  const user = useVoiceStore((s) => s.views[server]?.ownUserId) ?? ''
  const tone = useDefaultSkinTone(server, user)
  const options =
    !dismissed && !disabled && !busy && completion
      ? completeOptions(completion.kind, completion.query, members, customEmoji, tone)
      : []
  const emojiList = completion?.kind === ':'
  // #264: `:D` is an emoticon until a second character or an arrow key says
  // otherwise, so no row is selected and Enter sends it as typed. Tab then
  // accepts the first row (#309).
  const activeOption = chosenOption ?? (!emojiList || completion.query.length >= 2 ? 0 : null)
  const change = (value: string, position: number, refs: BridgeEmojiRef[]) => {
    if (edited) updateEdit(draftIdentity, edited, { text: value, selections: refs })
    else {
      const current = previewLinks(value, removed)
      updateDraft(draftIdentity, {
        text: value,
        selections: refs,
        removedLinks: removed.filter((key) => current.some((item) => item.key === key)),
      })
    }
    setCursor(position)
    setDismissed(false)
    setChosenOption(null)
    if (value.trim() && !offline && !disabled && !postingBlocked && target?.kind !== 'edit')
      notifyTyping(server, channel)
  }
  const insertTrigger = (trigger: string) => {
    const field = input.current
    if (!field) return
    const { start, end } = field.selection()
    const token = (start > 0 && !/\s/.test(draft[start - 1]!) ? ' ' : '') + trigger
    field.replace(draft.slice(0, start) + token + draft.slice(end), start + token.length)
  }
  const insertEmoji = (choice: EmojiChoice) => {
    const field = input.current
    if (!field) return
    const { start, end } = field.selection()
    const next = insertAt(draft, start, end, choice)
    field.replace(
      next.value,
      next.caret,
      next.caret,
      choice.kind === 'custom'
        ? { start: next.value.indexOf(':', start), id: choice.emoji.id }
        : undefined,
    )
  }
  const selectOption = (index: number) => {
    const option = options[index]
    if (!option || !completion) return
    const value = draft.slice(0, completion.start) + option.value + draft.slice(completion.end)
    const position = completion.start + option.value.length
    input.current?.replace(
      value,
      position,
      position,
      option.custom ? { start: completion.start, id: option.custom.id } : undefined,
    )
    setDismissed(true)
  }
  const format = (marker: string) => {
    const field = input.current
    if (!field) return
    const { start, end } = field.selection()
    const next = wrapSelection(draft, start, end, marker)
    field.replace(next.value, next.start, next.end)
  }
  const isEdit = !!edited
  useEffect(() => {
    // Opening the conversation or an edit moves focus here. When an edit
    // closes, leave it with a control the person has moved to meanwhile.
    if (isEdit || !opened.current || document.activeElement === document.body)
      input.current?.focus()
  }, [isEdit, opened])
  // Keep the same nonce when retrying an unchanged draft after an uncertain ack.
  const cannotSend =
    busy ||
    disabled ||
    postingBlocked ||
    offline ||
    unavailable ||
    (!draft.trim() && (!!edited || (!gif && !uploads.items.length))) ||
    (target?.kind !== 'edit' &&
      (!uploads.ready || ((uploads.items.length > 0 || !!gif) && !canAttach)))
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
        await chatAction(server, {
          kind: 'edit',
          message: target.message.id,
          content: draft,
          selections,
          revision: await editRevision(draftIdentity, server, target.message),
        })
        const composing = input.current?.composing() ?? false
        const sentEdit = { text: draft, selections }
        // The box stays editable while saving. Newer text keeps its edit open.
        if (keepNewerEdit(draftIdentity, target.message.id, sentEdit, composing)) return
      } else {
        // Recheck text from older drafts and drafts typed while the
        // catalog was loading. An already selected ID always wins.
        const content = suppressLinks(draft, removed)
        const sendRefs = trackEmoji(draft, content, content.length, selections, catalog.byName)
        const identity = JSON.stringify([
          content,
          sendRefs,
          gif?.id,
          target?.message.id ?? null,
          about ?? null,
          uploads.items.map((i) => i.source),
        ])
        await uploads.send((attachmentIds) =>
          sendMessage({
            serverId: server,
            channelId: channel,
            content,
            emojiSelections: sendRefs,
            ...(gif && { gifId: gif.id }),
            ...(about && { about }),
            replyTo: target?.message.id ?? null,
            attachmentIds,
            nonce: draftNonce(draftIdentity, identity),
          }),
        )
      }
      setDismissed(true)
      if (target?.kind !== 'edit') {
        // Keep anything typed after the sent text while the send was in flight.
        const now = readDraftText(draftIdentity)
        const rest = now.startsWith(sentText)
          ? now.slice(sentText.length).replace(/^\r?\n/, '')
          : now
        updateDraft(draftIdentity, {
          text: rest,
          ...(now.startsWith(sentText) && { removedLinks: [] }),
          selections: trackEmoji(now, rest, 0, readSelections(draftIdentity), catalog.byName),
          reply: null,
          about: null,
          gif: null,
        })
        setCursor(rest.length)
        uploads.clear()
      } else setCursor(0)
      clearDraftNonce(draftIdentity)
      cancel()
      sent()
    } catch (e) {
      const refused =
        e && typeof e === 'object' && 'code' in e && String(e.code).startsWith('server_')
      if (refused) {
        // A timeout or another session's post can race the live update.
        onServerRefusal?.()
        if (selections.length) refreshEmojiSet(server)
      }
      // A deletion can race Send before a new chat snapshot arrives.
      // Only a definitive lookup clears the displayed parent information.
      if (
        refused &&
        target?.kind === 'reply' &&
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
  const editor = (
    <div className="chat-editor">
      {target?.kind !== 'edit' && (
        <DraftLinks
          text={draft}
          busy={busy}
          removed={removed}
          toggle={(key) => {
            updateDraft(draftIdentity, {
              removedLinks: removed.includes(key)
                ? removed.filter((item) => item !== key)
                : [...removed, key],
            })
            input.current?.focus()
          }}
        />
      )}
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
      <EmojiCompletionsNotice options={emojiList && activeOption === null ? options : []} />
      {options.length > 0 && emojiList && (
        <EmojiCompletions
          id={`completion-${channel}`}
          typed={draft.slice(completion.start + 1, completion.end)}
          options={options}
          active={activeOption}
          server={summary ? serverName(summary) : null}
          onSelect={selectOption}
        />
      )}
      {options.length > 0 && !emojiList && (
        <div
          role="listbox"
          id={`completion-${channel}`}
          aria-label="Message completions"
          className="chat-completions"
        >
          {options.map((option, index) => (
            <button
              type="button"
              role="option"
              aria-selected={index === activeOption}
              id={`completion-${channel}-${index}`}
              tabIndex={-1}
              key={option.value}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => selectOption(index)}
            >
              {option.label}
            </button>
          ))}
        </div>
      )}
      <DraftField
        id={`compose-${channel}`}
        ref={input}
        value={draft}
        refs={selections}
        catalog={catalog}
        change={change}
        list={options.length ? `completion-${channel}` : undefined}
        option={
          options.length && activeOption !== null
            ? `completion-${channel}-${activeOption}`
            : undefined
        }
        onCursor={setCursor}
        describedBy={unavailable ? `reply-notice-${channel}` : `compose-hint-${channel}`}
        disabled={disabled}
        write={write}
        busy={busy}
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
              const next =
                e.key === 'ArrowDown' ? (activeOption ?? -1) + 1 : (activeOption ?? 0) - 1
              setChosenOption((next + options.length) % options.length)
              return
            }
            if (((e.key === 'Enter' && activeOption !== null) || e.key === 'Tab') && !e.shiftKey) {
              e.preventDefault()
              selectOption(activeOption ?? 0)
              return
            }
            if (e.key === 'Escape') {
              e.preventDefault()
              setDismissed(true)
              return
            }
          }
          if (e.key === 'ArrowUp' && !draft && !gif && !target && editLast) {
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
      <div className="chat-format-tools chat-send-tools">
        {target?.kind !== 'edit' && (
          <GifPicker
            server={server}
            disabled={disabled || busy || offline || !canAttach}
            onAdd={(gif) => {
              updateDraft(draftIdentity, { gif })
              input.current?.focus()
            }}
          />
        )}
        <ComposerEmojiTool server={server} disabled={disabled || busy} onChoose={insertEmoji} />
        <button
          type="submit"
          className="button primary chat-send"
          disabled={cannotSend}
          title={busy ? 'Sending…' : target?.kind === 'edit' ? 'Save edit' : 'Send'}
        >
          <SendHorizontal size={16} aria-hidden="true" />{' '}
          <span>{busy ? 'Sending…' : target?.kind === 'edit' ? 'Save edit' : 'Send'}</span>
        </button>
      </div>
      {error && <p role="alert">{error} Your message is still here; retry when ready.</p>}
    </div>
  )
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
      {target?.kind !== 'edit' && uploads.items.length > 0 && (
        <UploadList
          key={server}
          server={server}
          uploads={uploads}
          busy={busy}
          canRetry={!busy && !offline && !disabled && canAttach}
        />
      )}
      {gif && (
        <div className="gif-staged">
          <GifMedia key={gif.id} server={server} {...gif} mode="draft" />
          <div>
            <strong>{gif.title}</strong>
            <small>via Gifbox · Ready to send</small>
          </div>
          <button
            className="button secondary"
            type="button"
            disabled={busy}
            onClick={() => {
              updateDraft(draftIdentity, { gif: null })
              input.current?.focus()
            }}
          >
            Remove
          </button>
        </div>
      )}
      {about && drawAbout && (
        <div className="chat-about">
          <span className="sr-only">About</span>
          {drawAbout(about)}
          <button
            type="button"
            className="icon-button"
            aria-label="Don’t say what it’s about"
            disabled={busy}
            onClick={() => {
              updateDraft(draftIdentity, { about: null })
              input.current?.focus()
            }}
          >
            <X size={17} />
          </button>
        </div>
      )}
      {editor}
    </form>
  )
}
