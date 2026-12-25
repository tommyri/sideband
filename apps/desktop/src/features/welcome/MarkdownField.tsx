import { useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import {
  Bold,
  ChevronDown,
  Code,
  Ellipsis,
  Italic,
  Link,
  List,
  ListOrdered,
  Quote,
  Smile,
  Strikethrough,
} from 'lucide-react'
import { ActionMenu } from '../../components/ActionMenu'
import { EmojiPicker } from '../emoji/picker/EmojiPicker'
import { Dialog } from './Dialog'
import { webLink } from './model'

function Tool({
  label,
  icon,
  onClick,
  disabled,
}: {
  label: string
  icon: ReactNode
  onClick: () => void
  disabled: boolean
}) {
  return (
    <button type="button" title={label} aria-label={label} disabled={disabled} onClick={onClick}>
      {icon}
    </button>
  )
}

function LinkForm({
  initial,
  paused,
  cancel,
  insert,
}: {
  initial: string
  paused: boolean
  cancel: () => void
  insert: (source: string) => void
}) {
  const [text, setText] = useState(initial)
  const [url, setUrl] = useState('')
  const target = webLink(url)
  return (
    <Dialog title="Insert link" close={cancel}>
      <h2>Insert link</h2>
      <label>
        Link text
        <input value={text} onChange={(e) => setText(e.target.value)} />
      </label>
      <label>
        Address
        <input type="url" value={url} onChange={(e) => setUrl(e.target.value)} />
      </label>
      {url && !target ? (
        <p role="alert">Enter a complete HTTP or HTTPS address.</p>
      ) : (
        <p>Members open this link in their browser.</p>
      )}
      <footer>
        <button className="button secondary" onClick={cancel}>
          Cancel
        </button>
        <button
          className="button primary"
          disabled={paused || !text.trim() || !target}
          onClick={() => {
            insert(
              '[' +
                text.replace(/[\\[\]]/g, '\\$&') +
                '](' +
                target.replaceAll('(', '%28').replaceAll(')', '%29') +
                ')',
            )
          }}
        >
          Insert link
        </button>
      </footer>
    </Dialog>
  )
}

const defaultHeight = 120
const expandedHeight = 240

export function MarkdownField({
  name,
  value,
  onChange,
  server,
  placeholder,
  resizable = false,
  readOnly = false,
}: {
  name: string
  value: string
  onChange: (v: string) => void
  server: string
  placeholder?: string
  resizable?: boolean
  readOnly?: boolean
}) {
  const id = useId()
  const ref = useRef<HTMLTextAreaElement>(null)
  const [height, setHeight] = useState(defaultHeight)
  const expanded = height > defaultHeight
  const dragOrigin = useRef(0)
  const selection = useRef<[number, number] | null>(null)
  useLayoutEffect(() => {
    if (!selection.current || !ref.current) return
    ref.current.focus()
    ref.current.setSelectionRange(...selection.current)
    selection.current = null
  })
  const [popup, setPopup] = useState<string | null>(null)
  const [linkText, setLinkText] = useState('')
  function change(format: (s: string) => string, startOffset?: number) {
    const el = ref.current!
    const a = el.selectionStart,
      b = el.selectionEnd
    const selected = value.slice(a, b)
    const result = format(selected)
    const next = value.slice(0, a) + result + value.slice(b)
    if (next.length > 4096) return
    onChange(next)
    const start = a + (startOffset ?? result.length)
    selection.current = [start, start + (startOffset === undefined ? 0 : selected.length)]
  }
  const insert = (text: string) => {
    setPopup(null)
    change(() => text)
  }
  function wrap(marker: string) {
    const input = ref.current!
    const start = input.selectionStart,
      end = input.selectionEnd
    if (
      start >= marker.length &&
      value.slice(start - marker.length, start) === marker &&
      value.slice(end, end + marker.length) === marker
    ) {
      onChange(
        value.slice(0, start - marker.length) +
          value.slice(start, end) +
          value.slice(end + marker.length),
      )
      selection.current = [start - marker.length, end - marker.length]
    } else change((s) => marker + s + marker, marker.length)
  }
  function lines(prefix: string) {
    const el = ref.current!
    el.selectionStart = value.lastIndexOf('\n', el.selectionStart - 1) + 1
    change((s) =>
      s
        .split('\n')
        .map((line, i) => (prefix === '1.' ? String(i + 1) + '. ' : prefix) + line)
        .join('\n'),
    )
  }
  function closeEmoji() {
    const input = ref.current!
    selection.current = [input.selectionStart, input.selectionEnd]
    setPopup(null)
  }
  const tick = '`'
  return (
    <div className="welcome-field">
      <div className="welcome-field-label">
        <label htmlFor={id}>{name}</label>
        <span aria-hidden="true">Markdown</span>
        {resizable && (
          <button
            type="button"
            className="button secondary"
            aria-controls={id}
            aria-expanded={expanded}
            onClick={() => setHeight(expanded ? defaultHeight : expandedHeight)}
          >
            {expanded ? 'Collapse' : 'Expand'}
          </button>
        )}
      </div>
      <div className="welcome-format">
        <div
          role="toolbar"
          aria-disabled={readOnly || undefined}
          aria-label={name + ' formatting'}
          onKeyDown={(e) => {
            if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return
            const buttons = [...e.currentTarget.querySelectorAll('button')]
            const index = buttons.indexOf(document.activeElement as HTMLButtonElement)
            buttons[
              (index + buttons.length + (e.key === 'ArrowLeft' ? -1 : 1)) % buttons.length
            ]?.focus()
            e.preventDefault()
          }}
        >
          <ActionMenu
            label="Headings"
            disabled={readOnly}
            className="heading-tool"
            actions={[
              { label: 'Heading', onSelect: () => lines('# ') },
              { label: 'Subheading', onSelect: () => lines('## ') },
            ]}
          >
            H <ChevronDown size={14} />
          </ActionMenu>
          <i />
          <Tool disabled={readOnly} label="Bold" icon={<Bold />} onClick={() => wrap('**')} />
          <Tool disabled={readOnly} label="Italic" icon={<Italic />} onClick={() => wrap('*')} />
          <Tool
            disabled={readOnly}
            label="Strikethrough"
            icon={<Strikethrough />}
            onClick={() => wrap('~~')}
          />
          <i />
          <Tool
            disabled={readOnly}
            label="Bulleted list"
            icon={<List />}
            onClick={() => lines('- ')}
          />
          <Tool
            disabled={readOnly}
            label="Numbered list"
            icon={<ListOrdered />}
            onClick={() => lines('1.')}
          />
          <Tool disabled={readOnly} label="Quote" icon={<Quote />} onClick={() => lines('> ')} />
          <Tool
            disabled={readOnly}
            label="Inline code"
            icon={<Code />}
            onClick={() => wrap(tick)}
          />
          <Tool
            disabled={readOnly}
            label="Link"
            icon={<Link />}
            onClick={() => {
              setLinkText(value.slice(ref.current?.selectionStart, ref.current?.selectionEnd))
              setPopup('link')
            }}
          />
          <span className="welcome-insert-tools">
            <i />
            <Tool
              disabled={readOnly}
              label="Emoji"
              icon={<Smile />}
              onClick={() => setPopup('emoji')}
            />
            <ActionMenu
              label="More formatting"
              disabled={readOnly}
              className="more-tool"
              actions={[
                {
                  label: 'Code block',
                  onSelect: () =>
                    change(
                      (s) => '\n' + tick.repeat(3) + '\n' + s + '\n' + tick.repeat(3) + '\n',
                      5,
                    ),
                },
                { label: 'Divider', onSelect: () => insert('\n\n---\n\n') },
              ]}
            >
              <Ellipsis />
            </ActionMenu>
            <i />
            <ActionMenu
              label="Personalize"
              disabled={readOnly}
              className="personal-tool"
              actions={[
                {
                  label: 'Member username     {{username}}',
                  onSelect: () => insert('{{username}}'),
                },
                {
                  label: 'Server name     {{server_name}}',
                  onSelect: () => insert('{{server_name}}'),
                },
              ]}
            >
              <span>{'{ }'}</span> Personalize <ChevronDown size={14} />
            </ActionMenu>
          </span>
        </div>
        <textarea
          id={id}
          style={resizable ? { height } : undefined}
          ref={ref}
          value={value}
          placeholder={placeholder}
          maxLength={4096}
          readOnly={readOnly}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={(e) => {
            if (!readOnly && (e.ctrlKey || e.metaKey) && !e.altKey) {
              const mark: Record<string, string> = { b: '**', i: '*', e: tick }
              const marker = mark[e.key.toLowerCase()]
              if (marker) {
                e.preventDefault()
                e.stopPropagation()
                wrap(marker)
              }
            }
          }}
        />
        {resizable && (
          <span
            aria-hidden="true"
            className="greeting-grip"
            onPointerDown={(event) => {
              const input = ref.current
              if (!input || event.button !== 0 || !event.isPrimary || input.matches(':disabled'))
                return
              event.preventDefault()
              dragOrigin.current = event.clientY - input.offsetHeight
              event.currentTarget.setPointerCapture(event.pointerId)
            }}
            onPointerMove={(event) => {
              if (!event.currentTarget.hasPointerCapture(event.pointerId)) return
              setHeight(
                Math.min(
                  expandedHeight,
                  Math.max(defaultHeight, event.clientY - dragOrigin.current),
                ),
              )
            }}
          />
        )}
      </div>
      {popup === 'link' && (
        <LinkForm
          initial={linkText}
          paused={readOnly}
          cancel={() => setPopup(null)}
          insert={insert}
        />
      )}
      {popup === 'emoji' && !readOnly && (
        <Dialog title="Emoji" kind="welcome-emoji" close={closeEmoji}>
          <EmojiPicker
            server={server}
            standardOnly
            onChoose={(c) => insert(c.text)}
            onClose={closeEmoji}
          />
        </Dialog>
      )}
    </div>
  )
}
