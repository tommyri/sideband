import { useTime } from '../display/time'
import { useState } from 'react'
import { ArrowDown, ArrowUp, Check, ChevronRight } from 'lucide-react'
import { Dialog } from './Dialog'
import { MarkdownField } from './MarkdownField'
import { accents, move, summary, sectionName, webLink, type Block, type Page } from './model'
import { eventInstant, wallTime } from './time'

type Kind = Block['kind']
const kinds: Record<Kind, string> = {
  text: 'Use Markdown for a guide, rules or an introduction.',
  event: 'Show the date and time in each member’s time zone.',
  resources: 'Link to a website, documentation or social profile.',
}
const blank = { label: '', url: '' }
const zones = [...new Set(['UTC', ...Intl.supportedValuesOf('timeZone')])]
function emptyBlock(kind: Kind): Block {
  switch (kind) {
    case 'text':
      return { kind, body: '' }
    case 'resources':
      return { kind, buttons: [blank] }
    case 'event':
      return {
        kind,
        title: '',
        description: '',
        startsAtMs: 0,
        zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
      }
  }
}
function BlockEditor({
  initial,
  server,
  apply,
  cancel,
  remove,
  paused,
}: {
  initial: Block
  server: string
  apply: (b: Block) => void
  cancel: () => void
  remove?: () => void
  paused: boolean
}) {
  const localTime = useTime()
  const [block, setBlock] = useState(initial)
  const [time, setTime] = useState(() => {
    if (initial.kind === 'event' && initial.startsAtMs) {
      try {
        return wallTime(initial.startsAtMs, initial.zone)
      } catch {
        // A server or another OS may know a zone this device cannot resolve.
      }
    }
    return { date: '', time: '' }
  })
  const instant = block.kind === 'event' ? eventInstant(time.date, time.time, block.zone) : null
  const valid =
    block.kind === 'text'
      ? !!block.body.trim()
      : block.kind === 'event'
        ? !!block.title.trim() && instant !== null
        : block.buttons.length > 0 && block.buttons.every((b) => b.label.trim() && webLink(b.url))
  const title = block.kind === 'text' ? 'Text section' : sectionName('', block)
  return (
    <Dialog title={title} close={cancel} kind="welcome-section">
      <h2>{title}</h2>
      {block.kind === 'text' && (
        <>
          <p>Use a heading to help members find this section.</p>
          <MarkdownField
            server={server}
            name="Text"
            value={block.body}
            onChange={(body) => setBlock({ ...block, body })}
            readOnly={paused}
          />
          <p>This section stays in your draft until you publish.</p>
        </>
      )}
      {block.kind === 'event' && (
        <>
          <label>
            Title
            <input
              value={block.title}
              readOnly={paused}
              maxLength={120}
              onChange={(e) => setBlock({ ...block, title: e.target.value })}
            />
          </label>
          <div className="event-fields">
            <label>
              Date
              <input
                type="date"
                value={time.date}
                readOnly={paused}
                onChange={(e) => setTime({ ...time, date: e.target.value })}
              />
            </label>
            <label>
              Time
              <input
                type="time"
                value={time.time}
                readOnly={paused}
                onChange={(e) => setTime({ ...time, time: e.target.value })}
              />
            </label>
            <label>
              Time zone
              <select
                value={block.zone}
                disabled={paused}
                onChange={(e) => setBlock({ ...block, zone: e.target.value })}
              >
                {!zones.includes(block.zone) && <option>{block.zone}</option>}
                {zones.map((zone) => (
                  <option key={zone}>{zone}</option>
                ))}
              </select>
            </label>
          </div>
          {time.date && time.time && instant === null ? (
            <p role="alert">Choose a valid, unambiguous time in this time zone.</p>
          ) : (
            <p>
              Members see their local time.
              {instant !== null
                ? ' In New York this is ' + localTime.newYork.format(instant) + '.'
                : ''}
            </p>
          )}
          <label>
            Description
            <textarea
              maxLength={512}
              value={block.description}
              readOnly={paused}
              onChange={(e) => setBlock({ ...block, description: e.target.value })}
            />
          </label>
        </>
      )}
      {block.kind === 'resources' && (
        <>
          <p>Buttons open in the member’s browser. Only HTTP and HTTPS links are supported.</p>
          {block.buttons.map((button, i) => {
            const change = (value: typeof button) =>
              setBlock({ ...block, buttons: block.buttons.map((b, j) => (i === j ? value : b)) })
            return (
              <div key={i}>
                <div className="resource-fields">
                  <label>
                    Button label
                    <input
                      maxLength={120}
                      value={button.label}
                      readOnly={paused}
                      onChange={(e) => change({ ...button, label: e.target.value })}
                    />
                  </label>
                  <label>
                    Address
                    <input
                      type="url"
                      maxLength={2048}
                      value={button.url}
                      readOnly={paused}
                      onChange={(e) => change({ ...button, url: e.target.value })}
                    />
                  </label>
                  <button
                    disabled={paused}
                    onClick={() =>
                      setBlock({ ...block, buttons: block.buttons.filter((_, j) => i !== j) })
                    }
                  >
                    Remove
                  </button>
                </div>
                {button.url && !webLink(button.url) && (
                  <p role="alert">Include http:// or https:// in the address.</p>
                )}
              </div>
            )
          })}
          <button
            className="button secondary"
            disabled={paused || block.buttons.length >= 8}
            onClick={() => setBlock({ ...block, buttons: [...block.buttons, blank] })}
          >
            Add button
          </button>
          <p>Preview the labels before publishing. The links stay inactive in Preview.</p>
        </>
      )}
      {paused && <p role="status">Connection lost · Your changes stay here.</p>}
      <footer>
        {remove && (
          <button className="button secondary" disabled={paused} onClick={remove}>
            Remove section
          </button>
        )}
        <button className="button secondary" onClick={cancel}>
          Cancel
        </button>
        <button
          className="button primary"
          disabled={paused || !valid}
          onClick={() => apply(block.kind === 'event' ? { ...block, startsAtMs: instant! } : block)}
        >
          Apply to draft
        </button>
      </footer>
    </Dialog>
  )
}

export function Layout({
  page,
  server,
  update,
  onSectionOpen,
  open,
  paused,
}: {
  page: Page
  server: string
  update: (p: Partial<Page>) => void
  onSectionOpen: (open: boolean) => void
  open: (tab: number) => void
  paused: boolean
}) {
  type Editor = { id?: string; initial: Block } | 'add' | null
  const [editing, setEditor] = useState<Editor>(null)
  function setEditing(next: Editor) {
    setEditor(next)
    onSectionOpen(next !== null)
  }
  const details: Record<string, string> = {
    introduction: 'Cover and greeting',
    announcement: page.announcement?.title ?? '',
    shortcuts: page.shortcuts.length + ' chats',
  }
  const cancel = () => setEditing(null)
  return (
    <>
      <div className="accent-choices">
        <strong>Accent</strong>
        {accents.map((name) => (
          <button
            key={name}
            disabled={paused}
            aria-pressed={page.accent === name}
            data-welcome-accent={name}
            onClick={() => update({ accent: name })}
          >
            <i />
            {sectionName(name)}
            {page.accent === name && <Check size={16} />}
          </button>
        ))}
      </div>
      <div className="welcome-row">
        <strong>Section order</strong>
        <button
          className="button secondary"
          disabled={paused || Object.keys(page.sections).length >= 12}
          onClick={() => setEditing('add')}
        >
          Add section
        </button>
      </div>
      <div className="welcome-order">
        {page.order.map((id, i) => {
          const b = page.sections[id]
          const title = sectionName(id, b)
          return (
            <div key={id} className="welcome-row">
              <strong>{title}</strong>
              <span>{b ? summary(b) : details[id]}</span>
              {[
                [-1, 'up'],
                [1, 'down'],
              ].map(([delta, direction]) => {
                const next = i + Number(delta)
                return (
                  <button
                    className="order-step"
                    key={direction}
                    disabled={paused}
                    aria-label={'Move ' + title + ' ' + direction}
                    aria-disabled={next < 0 || next >= page.order.length}
                    onClick={() => {
                      if (next >= 0 && next < page.order.length)
                        update({ order: move(page.order, i, Number(delta)) })
                    }}
                  >
                    {delta === 1 ? <ArrowDown size={18} /> : <ArrowUp size={18} />}
                  </button>
                )
              })}
              <button
                aria-label={'Edit ' + title}
                disabled={paused && !!b}
                onClick={() =>
                  b
                    ? setEditing({ id, initial: b })
                    : open(['introduction', 'announcement', 'shortcuts'].indexOf(id))
                }
              >
                Edit
              </button>
            </div>
          )
        })}
      </div>
      {editing === 'add' ? (
        <Dialog title="Add section" close={cancel} kind="welcome-add">
          <h2>Add section</h2>
          <p>Add to your draft, then move the section into place.</p>
          {Object.entries(kinds).map(([kind, description]) => (
            <button
              key={kind}
              className="add-section"
              disabled={paused}
              onClick={() => setEditing({ initial: emptyBlock(kind as Kind) })}
            >
              <strong>{sectionName(kind)}</strong>
              <span>{description}</span>
              <ChevronRight size={16} />
            </button>
          ))}
          <footer>
            <button onClick={cancel} className="button secondary">
              Cancel
            </button>
          </footer>
        </Dialog>
      ) : (
        editing && (
          <BlockEditor
            server={server}
            paused={paused}
            initial={editing.initial}
            cancel={cancel}
            remove={
              editing.id
                ? () => {
                    const sections = { ...page.sections }
                    delete sections[editing.id!]
                    update({ sections, order: page.order.filter((id) => id !== editing.id) })
                    cancel()
                  }
                : undefined
            }
            apply={(block) => {
              const id = editing.id ?? crypto.randomUUID()
              update({
                sections: { ...page.sections, [id]: block },
                order: editing.id ? page.order : [...page.order, id],
              })
              cancel()
            }}
          />
        )
      )}
    </>
  )
}
