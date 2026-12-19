import { useEffect, useRef, useState } from 'react'
import { Hash, MessageCircle } from 'lucide-react'
import { ActionMenu } from '../../components/ActionMenu'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import type { ServerView } from '../../lib/generated/ServerView'
import { errorText } from '../chat/api'
import { useSettingsUpdates, settingsConflict } from '../admin/useSettingsUpdates'
import { uploadServerIcon } from '../admin/serverSettingsApi'
import { AdminSurface } from '../settings/AdminSurface'
import { Dialog } from './Dialog'
import { MarkdownField } from './MarkdownField'
import { Layout } from './Layout'
import { DefaultWelcome } from '../channels/ServerLanding'
import { WelcomeContent } from './WelcomeContent'
import { WelcomeReview } from './review'
import {
  move,
  version,
  chats,
  hasContent,
  same,
  welcomePage,
  type Draft,
  type Page,
  type Publication,
} from './model'
import './editor.css'

const tabs = ['Greeting and cover', 'Announcement', 'Shortcuts', 'Layout']
type Props = { server: ServerSummary; view: ServerView; close: () => void }
function Shortcuts({
  view,
  ids,
  change,
}: {
  view: ServerView
  ids: string[]
  change: (ids: string[]) => void
}) {
  const available = chats(view)
  const options = available.filter((c) => !ids.includes(c.id))
  return (
    <>
      <div className="welcome-row">
        <h3>Channel shortcuts</h3>
        <ActionMenu
          label="Add shortcut"
          className="button secondary"
          disabled={!options.length || ids.length >= 12}
          actions={options.map((c) => ({
            label: c.roomChat ? c.name + ' chat' : '#' + c.name,
            onSelect: () => change([...ids, c.id]),
          }))}
        >
          Add shortcut
        </ActionMenu>
      </div>
      <p>
        Members only see chats they can open. Room shortcuts open messages without joining voice.
      </p>
      {ids.map((id, i) => {
        const chat = available.find((c) => c.id === id)
        return (
          chat && (
            <div key={id} className="welcome-row chat-order">
              {chat.roomChat ? <MessageCircle size={16} /> : <Hash size={16} />}
              <strong>
                {chat.name}
                {chat.roomChat ? ' chat' : ''}
              </strong>
              {i > 0 && (
                <button className="button secondary" onClick={() => change(move(ids, i, -1))}>
                  Move up
                </button>
              )}
              {i + 1 < ids.length && (
                <button className="button secondary" onClick={() => change(move(ids, i, 1))}>
                  Move down
                </button>
              )}
              <button
                className="button secondary"
                onClick={() => change(ids.filter((key) => key !== id))}
              >
                Remove
              </button>
            </div>
          )
        )
      })}
    </>
  )
}

export function WelcomeEditor({ server, view, close }: Props) {
  const [opening, setOpening] = useState<Publication>()
  const [draft, setDraft] = useState<Draft>()
  const [tab, setTab] = useState(0)
  const [popup, setPopup] = useState<'reset' | 'preview' | null>(null)
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [notice, setNotice] = useState('')
  const [sectionOpen, setSectionOpen] = useState(false)
  const [dragging, setDragging] = useState(false)
  const dropZone = useRef<HTMLDivElement>(null)
  // The editor owns file drops while visible, including its backdrop and nested dialogs.
  useEffect(() => {
    function guard(event: DragEvent) {
      if (!event.dataTransfer?.types.includes('Files')) return
      event.preventDefault()
      if (event.type === 'drop' || !dropZone.current?.contains(event.target as Node)) {
        setDragging(false)
      }
      if (!dropZone.current?.contains(event.target as Node)) {
        event.dataTransfer.dropEffect = 'none'
        event.stopPropagation()
      }
    }
    window.addEventListener('dragover', guard, true)
    window.addEventListener('drop', guard, true)
    return () => {
      window.removeEventListener('dragover', guard, true)
      window.removeEventListener('drop', guard, true)
    }
  }, [])
  const image = useRef<HTMLInputElement>(null)
  const body = useRef<HTMLDivElement>(null)
  const connected = server.status.kind === 'connected'
  const dirty = !!draft && !same(opening?.page, draft.page)
  const { newer, apply, refresh } = useSettingsUpdates<Publication>({
    server: server.id,
    kind: 'welcomePageChanged',
    read: welcomePage,
    enabled: connected,
    // A section form has its own unsaved values. Accept the next snapshot
    // once it returns, so Apply cannot silently overwrite another editor.
    busy: busy || sectionOpen,
    dirty: dirty || popup === 'reset',
    revision: opening && version(opening),
    revisionOf: version,
    loaded: (next) => {
      setOpening(next)
      setDraft(next)
      setError('')
      setNotice('')
    },
    failed: (e) => setError(errorText(e)),
  })
  function change(patch: Partial<Page>, coverImage = draft?.coverImage ?? null) {
    if (!draft) return
    setDraft({ page: { ...draft.page, ...patch }, coverImage })
    setNotice('')
    setError('')
  }
  function select(index: number) {
    setTab(index)
    if (body.current) body.current.scrollTop = 0
  }
  function validate() {
    const page = draft?.page
    if (!page) return false
    const invalid = (index: number, selector: string, message: string) => {
      select(index)
      setError(message)
      requestAnimationFrame(() => body.current?.querySelector<HTMLElement>(selector)?.focus())
      return false
    }
    if (page.announcement && (!page.announcement.title.trim() || !page.announcement.body.trim()))
      return invalid(
        1,
        page.announcement.title.trim() ? 'textarea' : 'input',
        'Enter a title and message or clear both fields.',
      )
    return true
  }
  async function choose(file?: File) {
    if (!draft || !file || busy || !connected || popup) return
    if (
      !['image/jpeg', 'image/png', 'image/webp'].includes(file.type) ||
      !file.size ||
      file.size > 2 * 1024 * 1024
    ) {
      setError(
        file.size > 2 * 1024 * 1024
          ? 'This image is too large. Choose a file up to 2 MiB. Your cover is unchanged.'
          : 'Choose a PNG, JPEG or WebP image up to 2 MiB.',
      )
      return
    }
    setBusy(true)
    try {
      const preview = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader()
        reader.onload = () => resolve(String(reader.result))
        reader.onerror = () => reject(new Error('Could not read the image.'))
        reader.readAsDataURL(file)
      })
      const check = new Image()
      check.src = preview
      await check.decode()
      if (check.naturalWidth > 4096 || check.naturalHeight > 4096)
        throw new Error('Choose a cover up to 4096 by 4096 pixels.')
      change({ cover: { id: '', alt: '' } }, preview)
    } catch (e) {
      setError(errorText(e))
    } finally {
      setBusy(false)
    }
  }
  async function save(reset = false) {
    if (!draft || !opening || busy || !connected || newer || (!reset && !validate())) return
    setBusy(true)
    setError('')
    setPopup(null)
    try {
      const revision = opening.revision
      let page = draft.page
      if (!reset && page.cover && !page.cover.id) {
        if (!draft.coverImage) throw new Error('Choose the cover image again.')
        const id = await uploadServerIcon(
          server.id,
          draft.coverImage.slice(draft.coverImage.indexOf(',') + 1),
        )
        page = { ...page, cover: { ...page.cover, id } }
        setDraft({ ...draft, page })
      }
      const saved = await welcomePage(
        server.id,
        reset ? { action: 'reset', revision } : { action: 'publish', revision, page },
      )
      apply(saved)
      if (reset) select(0)
      setNotice(reset ? 'Default restored' : 'Published')
    } catch (e) {
      if (settingsConflict(e)) {
        refresh()
        setError('Welcome changed. Review changes before publishing.')
      } else setError(errorText(e))
    } finally {
      setBusy(false)
    }
  }
  const page = draft?.page
  // A channel can disappear from the view before the server refresh completes.
  const visible = new Set(chats(view).map((c) => c.id))
  const shortcuts = page?.shortcuts.filter((id) => visible.has(id)) ?? []
  const note = page?.announcement
  const { displayName } = view.members.find((m) => m.id === view.ownUserId) ??
    view.ownIdentity ?? { displayName: '' }
  const author = same(note, opening?.page.announcement) ? opening?.author : displayName
  const editAnnouncement = (title: string, content: string) =>
    change({ announcement: title || content ? { title, body: content } : null })
  return (
    <AdminSurface
      title="Welcome page"
      className="welcome-dialog welcome-editor"
      close={close}
      busy={busy}
      dirty={dirty}
    >
      <div
        role="tablist"
        aria-label="Welcome page sections"
        onKeyDown={(e) => {
          if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(e.key)) return
          e.preventDefault()
          const idx =
            e.key === 'Home'
              ? 0
              : e.key === 'End'
                ? tabs.length - 1
                : (tab + tabs.length + (e.key === 'ArrowLeft' ? -1 : 1)) % tabs.length
          select(idx)
          e.currentTarget.querySelectorAll('button')[idx]?.focus()
        }}
      >
        {tabs.map((name, i) => (
          <button
            key={name}
            type="button"
            role="tab"
            id={'welcome-tab-' + i}
            aria-selected={tab === i}
            tabIndex={tab === i ? 0 : -1}
            aria-controls="welcome-pane"
            onClick={() => select(i)}
          >
            {name}
          </button>
        ))}
      </div>
      <div
        className="welcome-body"
        ref={body}
        role="tabpanel"
        id="welcome-pane"
        aria-labelledby={'welcome-tab-' + tab}
      >
        {!connected ? (
          <p role="alert">Connect to this server to edit Welcome.</p>
        ) : page && draft && opening ? (
          <fieldset disabled={busy}>
            {tab === 0 && (
              <>
                <MarkdownField
                  name="Greeting"
                  resizable
                  server={server.id}
                  value={page.greeting}
                  onChange={(greeting) => change({ greeting })}
                  placeholder="Introduce your community"
                />
                <strong>Cover image</strong>
                <input
                  type="file"
                  hidden
                  ref={image}
                  aria-label="Cover image"
                  accept="image/png,image/jpeg,image/webp"
                  onChange={(e) => {
                    void choose(e.target.files?.[0])
                    e.target.value = ''
                  }}
                />
                <div className="cover-tools">
                  <div
                    className="cover-drop"
                    ref={dropZone}
                    data-dragging={dragging}
                    onDragOver={(event) => {
                      if (!event.dataTransfer.types.includes('Files') || busy || popup) return
                      event.preventDefault()
                      event.stopPropagation()
                      event.dataTransfer.dropEffect = 'copy'
                      setDragging(true)
                    }}
                    onDragLeave={() => setDragging(false)}
                    onDrop={(event) => {
                      if (!event.dataTransfer.types.includes('Files')) return
                      event.preventDefault()
                      event.stopPropagation()
                      setDragging(false)
                      if (busy || popup) return
                      if (event.dataTransfer.files.length !== 1) {
                        setError('Drop one image at a time. Your cover is unchanged.')
                        return
                      }
                      void choose(event.dataTransfer.files[0])
                    }}
                  >
                    {page.cover && draft.coverImage && (
                      <img
                        draggable={false}
                        src={draft.coverImage}
                        alt={page.cover.alt.trim() ? page.cover.alt : ''}
                      />
                    )}
                    {dragging ? (
                      <span>{page.cover ? 'Drop to replace' : 'Drop to add'}</span>
                    ) : (
                      !page.cover && <span>Drop an image here</span>
                    )}
                  </div>
                  <div>
                    <button className="button secondary" onClick={() => image.current?.click()}>
                      {page.cover ? 'Replace image' : 'Choose image'}
                    </button>
                    {page.cover && (
                      <button
                        className="button secondary"
                        onClick={() => change({ cover: null }, null)}
                      >
                        Remove
                      </button>
                    )}
                    <p>PNG, JPEG or WebP up to 2 MiB</p>
                  </div>
                </div>
                {page.cover && (
                  <label>
                    Alt text (optional)
                    <input
                      aria-describedby="cover-description-help"
                      placeholder="Describe what the image shows"
                      maxLength={512}
                      value={page.cover.alt}
                      onChange={(e) =>
                        change({ cover: { id: page.cover!.id, alt: e.target.value } })
                      }
                    />
                  </label>
                )}
                {page.cover && (
                  <p id="cover-description-help">
                    Describe anything people need to know that isn’t in the greeting.
                  </p>
                )}
              </>
            )}
            {tab === 1 && (
              <>
                <h3>Featured announcement</h3>
                <p>
                  Members see who last edited this announcement. Clear both fields to remove it.
                </p>
                <label>
                  Title
                  <input
                    placeholder="Title"
                    maxLength={120}
                    value={note?.title ?? ''}
                    onChange={(e) => editAnnouncement(e.target.value, note?.body ?? '')}
                  />
                </label>
                <MarkdownField
                  name="Message"
                  server={server.id}
                  value={note?.body ?? ''}
                  placeholder="Message"
                  onChange={(v) => editAnnouncement(note?.title ?? '', v)}
                />
                {note && author && <strong className="byline">Announcement from {author}</strong>}
              </>
            )}
            {tab === 2 && (
              <Shortcuts
                view={view}
                ids={shortcuts}
                change={(shortcuts) => change({ shortcuts })}
              />
            )}
            {tab === 3 && (
              <Layout
                onSectionOpen={setSectionOpen}
                page={{ ...page, shortcuts }}
                update={change}
                server={server.id}
                open={select}
              />
            )}
          </fieldset>
        ) : (
          !error && <p>Loading…</p>
        )}
      </div>
      {error && <p role="alert">{error}</p>}
      {newer && opening && draft && (
        <WelcomeReview
          opening={opening}
          latest={newer}
          draft={draft}
          view={view}
          apply={(next) => {
            apply(newer)
            setDraft(next)
            setPopup(null)
          }}
        />
      )}
      <footer>
        <span role="status">
          {busy ? 'Saving…' : notice || (dirty ? 'Unpublished changes' : '')}
        </span>
        {opening && hasContent(opening.page) ? (
          <button
            className="button secondary"
            disabled={busy || !!newer || !connected}
            onClick={() => setPopup('reset')}
          >
            Reset to default
          </button>
        ) : (
          <p>All sections are optional.</p>
        )}
        <button
          className="button secondary"
          disabled={busy || !draft}
          onClick={() => {
            if (validate()) setPopup('preview')
          }}
        >
          Preview
        </button>
        <button
          className="button primary"
          disabled={!connected || busy || !dirty || !!newer}
          onClick={() => void save()}
        >
          Publish
        </button>
      </footer>
      {popup === 'preview' && draft && (
        <Dialog title="Preview" kind="welcome-preview" close={() => setPopup(null)}>
          <header>
            <h3>Preview</h3>
            <p>Links and shortcuts are inactive in preview.</p>
            <button className="button secondary" onClick={() => setPopup(null)}>
              Back to editor
            </button>
          </header>
          {hasContent(draft.page) ? (
            <WelcomeContent {...draft} server={server} view={view} author={author ?? null} />
          ) : (
            <DefaultWelcome server={server} view={view} />
          )}
        </Dialog>
      )}
      {popup === 'reset' && !newer && (
        <Dialog title="Reset to default?" kind="welcome-reset" close={() => setPopup(null)}>
          <h2>Reset to default?</h2>
          <p>
            This removes the cover, accent and all sections, including events, resources and
            shortcuts. Everyone on {server.label} will see the default Welcome page immediately.
          </p>
          <footer>
            <button className="button secondary" onClick={() => setPopup(null)}>
              Cancel
            </button>
            <button className="button primary" onClick={() => void save(true)}>
              Reset to default
            </button>
          </footer>
        </Dialog>
      )}
    </AdminSurface>
  )
}
