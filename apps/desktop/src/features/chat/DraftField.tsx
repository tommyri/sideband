import {
  useCallback,
  useEffect,
  useEffectEvent,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  type KeyboardEventHandler,
  type Ref,
} from 'react'
import type { BridgeEmojiRef } from '../../lib/generated/BridgeEmojiRef'
import type { EmojiSet } from '../emoji/useEmojiSet'
import { trackEmoji } from './emojiBindings'
import { draftEmoji } from './draftEmoji'
import { readRange, readText, renderDraft, writeRange, type Endpoints } from './draftFieldDom'

type Choice = { start: number; id: string }
type Snapshot = { value: string; refs: BridgeEmojiRef[]; range: Endpoints }
export type DraftInput = {
  focus: () => void
  selection: () => { start: number; end: number }
  /** An input method is composing text that `value` does not have yet. */
  composing: () => boolean
  replace: (value: string, start: number, end?: number, choice?: Choice) => void
}

type Props = {
  ref: Ref<DraftInput>
  id: string
  describedBy: string
  list?: string
  option?: string
  value: string
  refs: BridgeEmojiRef[]
  catalog: EmojiSet
  disabled: boolean
  /** What it says while it's empty. */
  write?: string
  busy: boolean
  change: (value: string, cursor: number, refs: BridgeEmojiRef[]) => void
  onCursor: (cursor: number) => void
  onKeyDown: KeyboardEventHandler<HTMLElement>
}

const limit = 4000
const caret = (position: number) => ({ anchor: position, focus: position })

/** A native plain-text editor. Only images from the active catalog are
 * inserted into the DOM. The rest stays text, including Markdown syntax. */
export function DraftField({
  ref,
  value,
  refs,
  catalog,
  disabled,
  write,
  busy,
  change,
  onCursor,
  onKeyDown,
  ...props
}: Props) {
  const editor = useRef<HTMLDivElement | HTMLTextAreaElement>(null)
  const composing = useRef(false)
  const range = useRef(caret(value.length))
  const pending = useRef(false)
  const restoreFocus = useRef(false)
  const failed = useRef(new Set<string>())
  const history = useRef<{ undo: Snapshot[]; redo: Snapshot[]; value: string }>({
    undo: [],
    redo: [],
    value,
  })
  const inline = catalog.supported
  const attrs = {
    id: props.id,
    'aria-autocomplete': 'list',
    'aria-controls': props.list,
    'aria-activedescendant': props.option,
    'aria-describedby': props.describedBy,
    'aria-busy': busy,
    'aria-label': 'Message',
  } as const
  const placeholder = disabled
    ? 'You cannot send messages right now'
    : (write ?? 'Write a message…')

  function remember() {
    const input = editor.current
    if (input instanceof HTMLTextAreaElement)
      range.current = { anchor: input.selectionStart, focus: input.selectionEnd }
    else if (input) range.current = readRange(input) ?? range.current
    return range.current
  }
  function selection() {
    const { anchor, focus } = remember()
    return { start: Math.min(anchor, focus), end: Math.max(anchor, focus) }
  }
  function focus() {
    const field = editor.current
    field?.focus()
    if (field instanceof HTMLDivElement) writeRange(field, range.current)
  }
  function snapshot(): Snapshot {
    return { value, refs, range: range.current }
  }
  function apply(next: Snapshot) {
    history.current.value = next.value
    range.current = next.range
    pending.current = true
    change(next.value, next.range.focus, next.refs)
  }
  function edit(text: string, next: Endpoints, choice?: Choice) {
    if (inline) {
      // Replacing a shortcode with an image breaks the browser's DOM undo
      // chain. Keep a bounded history in source coordinates, including IDs.
      const { undo, redo } = history.current
      undo.push(snapshot())
      if (undo.length > 100) undo.shift()
      redo.length = 0
    }
    apply({
      value: text,
      range: next,
      refs: trackEmoji(value, text, next.focus, refs, catalog.byName, choice),
    })
  }
  function undo(redo: boolean) {
    remember()
    const h = history.current
    const next = (redo ? h.redo : h.undo).pop()
    if (!next) return
    ;(redo ? h.undo : h.redo).push(snapshot())
    apply(next)
  }
  function insert(text: string) {
    const { start, end } = selection()
    const size = limit - value.length + end - start
    let replacement = text.replace(/\r\n?/g, '\n').slice(0, size)
    if (/[\ud800-\udbff]$/.test(replacement)) replacement = replacement.slice(0, -1)
    edit(value.slice(0, start) + replacement + value.slice(end), caret(start + replacement.length))
  }
  function readInput(field: HTMLDivElement) {
    if (composing.current) return
    const text = readText(field)
    if (text.length > limit) {
      renderDraft(field, value, draftEmoji(value, refs, catalog))
      writeRange(field, range.current)
    } else if (text !== value) {
      edit(text, readRange(field) ?? caret(text.length))
    }
  }

  useImperativeHandle(ref, () => ({
    focus,
    selection,
    composing: () => composing.current,
    replace(text, start, end = start, choice) {
      remember()
      if (text.length <= limit) {
        edit(text, { anchor: start, focus: end }, choice)
        restoreFocus.current = true
      } else focus()
    },
  }))

  // The server catalog can arrive after the user has started typing.
  // Capture focus while the outgoing field is still in the document.
  const attach = useCallback((field: HTMLDivElement | HTMLTextAreaElement | null) => {
    if (!field) return
    editor.current = field
    return () => {
      restoreFocus.current = document.activeElement === field
      editor.current = null
    }
  }, [])
  useLayoutEffect(() => {
    if (composing.current) return
    if (history.current.value !== value) {
      // A successful send or another external draft change starts a new edit.
      history.current = { undo: [], redo: [], value }
      range.current = caret(value.length)
      pending.current = true
    }
    const field = editor.current
    const restore = restoreFocus.current
    if (field instanceof HTMLDivElement) {
      if (!pending.current) range.current = readRange(field) ?? range.current
      const images = draftEmoji(value, refs, catalog).filter(
        (image) => !failed.current.has(image.image),
      )
      const changed = renderDraft(field, value, images)
      if (restore) field.focus()
      if ((changed || restore) && document.activeElement === field) writeRange(field, range.current)
    } else if (restore && field) {
      field.focus()
      field.setSelectionRange(range.current.anchor, range.current.focus)
    }
    restoreFocus.current = pending.current = false
  }, [value, refs, catalog])

  const selectionChanged = useEffectEvent(() => {
    if (document.activeElement === editor.current && !composing.current) onCursor(remember().focus)
  })
  const beforeInput = useEffectEvent((event: InputEvent) => {
    if (composing.current) return
    remember()
    if (event.inputType === 'historyUndo' || event.inputType === 'historyRedo') {
      event.preventDefault()
      undo(event.inputType === 'historyRedo')
    }
  })
  useEffect(() => {
    const field = editor.current
    if (!(field instanceof HTMLDivElement)) return
    document.addEventListener('selectionchange', selectionChanged)
    field.addEventListener('beforeinput', beforeInput)
    return () => {
      document.removeEventListener('selectionchange', selectionChanged)
      field.removeEventListener('beforeinput', beforeInput)
    }
  }, [inline])

  // Older webviews need the number of lines when the plain textarea wraps. Lines
  // rather than a height, so that it can still shrink in a low window.
  useLayoutEffect(() => {
    const field = editor.current
    if (
      !(field instanceof HTMLTextAreaElement) ||
      globalThis.CSS?.supports('field-sizing', 'content')
    )
      return
    const fit = () => {
      const { lineHeight, paddingTop, paddingBottom } = getComputedStyle(field)
      const padding = parseFloat(paddingTop) + parseFloat(paddingBottom)
      field.rows = 1
      field.rows = Math.max(
        1,
        Math.round((field.scrollHeight - padding) / parseFloat(lineHeight)) || 1,
      )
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
  }, [value, inline])
  if (!inline)
    return (
      <textarea
        {...attrs}
        ref={attach}
        value={value}
        disabled={disabled}
        placeholder={placeholder}
        rows={1}
        maxLength={limit}
        onKeyDown={onKeyDown}
        onSelect={(e) => {
          remember()
          onCursor(e.currentTarget.selectionStart)
        }}
        onChange={(e) => edit(e.target.value, caret(e.target.selectionStart))}
      />
    )

  return (
    <div
      {...attrs}
      ref={attach}
      className="chat-draft"
      contentEditable={disabled ? false : 'plaintext-only'}
      role="textbox"
      spellCheck
      aria-multiline="true"
      aria-disabled={disabled}
      data-placeholder={value ? undefined : placeholder}
      onCompositionStart={() => {
        remember()
        composing.current = true
      }}
      onCompositionEnd={(event) => {
        composing.current = false
        readInput(event.currentTarget)
      }}
      onInput={(event) => readInput(event.currentTarget)}
      onBlur={remember}
      onKeyDown={(event) => {
        if (composing.current || event.nativeEvent.isComposing || disabled) return
        const key = event.key.toLowerCase()
        if ((event.ctrlKey || event.metaKey) && (key === 'z' || key === 'y')) {
          event.preventDefault()
          undo(event.shiftKey || key === 'y')
          return
        }
        onKeyDown(event)
      }}
      onPaste={(event) => {
        event.preventDefault()
        if (disabled || event.clipboardData.files.length) return
        const text = event.clipboardData.getData('text/plain')
        if (text) insert(text)
      }}
      onDrop={(event) => event.preventDefault()}
      onCopy={(event) => {
        const { start, end } = selection()
        event.preventDefault()
        event.clipboardData.setData('text/plain', value.slice(start, end))
      }}
      onCut={(event) => {
        const { start, end } = selection()
        event.preventDefault()
        event.clipboardData.setData('text/plain', value.slice(start, end))
        if (!disabled && start !== end) insert('')
      }}
      onErrorCapture={(event) => {
        if (!(event.target instanceof HTMLImageElement)) return
        const field = event.currentTarget
        const img = event.target
        failed.current.add(img.getAttribute('src')!)
        remember()
        img.replaceWith(img.alt)
        if (document.activeElement === field) writeRange(field, range.current)
      }}
    />
  )
}
