// The emoji picker (#99), one component for every place that picks an emoji.
// The composer opens it from its Emoji tool; reactions (#79) can open the same
// one under a message. It reads the server's name, the member and their
// permissions from the app's stores, loads the server's custom emoji itself,
// and gives the chosen emoji back through `onChoose`.
import { Clock, Search, X } from 'lucide-react'
import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { useAppStore } from '../../../store/app-store'
import { useVoiceStore } from '../../voice/store'
import { serverName as nameOf } from '../../../lib/serverName'
import { initials } from '../../../lib/initials'
import type { EmojiView } from '../api'
import {
  browse,
  choice,
  layout,
  move,
  noResults,
  recentKey,
  rowOf,
  searchSections,
  skinToneNames,
  spokenName,
  withTone,
  HEADING,
  SEARCH_MAX_LENGTH,
  type EmojiChoice,
  type PickerItem,
  type SkinTone,
  type StandardItem,
} from './model'
import {
  rememberEmoji,
  setDefaultSkinTone,
  useDefaultSkinTone,
  useRecentEmoji,
} from './preferences'
import { useServerEmoji } from './useServerEmoji'
import { CustomEmojiImage } from './CustomEmojiImage'
import { useImageStatus, type ImageStatus } from './useImageStatus'
import { EmojiMenu } from './EmojiMenu'
import { AddEmojiDialog, LimitDialog } from './AddEmojiDialog'
import { RemoveEmojiDialog } from './RemoveEmojiDialog'
import { useDismiss } from './useDismiss'
import './picker.css'

export type { EmojiChoice } from './model'

export type EmojiPickerProps = {
  /** The server whose custom emoji, recents and permissions apply. */
  server: string
  /** A choice, by Enter, Space, a click or a skin tone for one use. */
  onChoose: (choice: EmojiChoice) => void
  /** Escape with nothing else open; the opener returns focus. */
  onClose: () => void
  /** The picker's accessible name. */
  label?: string
  /** The footer line while no emoji is under the keyboard or the pointer. */
  hint?: string
}

const waveSkins = ['👋', '👋🏻', '👋🏼', '👋🏽', '👋🏾', '👋🏿']
const wave = (tone: SkinTone) => waveSkins[tone]!
const VIEWPORT = 267
const OVERSCAN = 160

// Overlays and the keyboard position hold an emoji by its key (and a menu
// by the custom emoji's id), never by its index: a set change moves items.
type Menu = { key: string; emojiId: string }
/** The keyboard position: an item by key, or by index until one is known. */
type Position = { key: string | null; index: number }
type Dialog = { kind: 'add' } | { kind: 'limit' } | { kind: 'remove'; emoji: EmojiView }

export function EmojiPicker({
  server,
  onChoose,
  onClose,
  label = 'Emoji picker',
  hint = 'Type to search. Arrow keys move through the grid.',
}: EmojiPickerProps) {
  const id = useId()
  const summary = useAppStore((s) => s.servers.find((entry) => entry.id === server))
  const serverName = summary ? nameOf(summary) : 'This server'
  const view = useVoiceStore((s) => s.views[server])
  const user = view?.ownUserId ?? ''
  const canCreate = !!view?.canCreateEmoji
  const { set, loading } = useServerEmoji(server)
  const supported = !!set?.supported
  const custom = useMemo(() => (supported ? (set?.emoji ?? []) : null), [supported, set])
  const tone = useDefaultSkinTone(server, user)
  const recents = useRecentEmoji(server, user)
  const [query, setQuery] = useState('')
  const searching = query.trim().length > 0

  const { tabs, sections: browsed } = useMemo(
    () => browse({ serverName, custom, canAdd: canCreate, recents, tone }),
    [serverName, custom, canCreate, recents, tone],
  )
  const sections = useMemo(
    () => (searching ? searchSections(query, serverName, custom, tone) : browsed),
    [searching, query, serverName, custom, tone, browsed],
  )
  const grid = useMemo(() => layout(sections), [sections])
  const empty = searching && !grid.items.length

  const [active, setActivePosition] = useState<Position | null>(null)
  const [hoveredKey, setHovered] = useState<string | null>(null)
  const [focus, setFocus] = useState<'search' | 'grid' | 'other'>('search')
  const [scrollTop, setScrollTop] = useState(0)
  const [toneMenu, setToneMenu] = useState(false)
  const [toneKey, setTonePopover] = useState<string | null>(null)
  const [menu, setMenu] = useState<Menu | null>(null)
  const [dialog, setDialog] = useState<Dialog | null>(null)
  const [pendingNew, setPendingNew] = useState<string | null>(null)
  const [notice, setNotice] = useState('')
  const [tabFocus, setTabFocus] = useState(0)
  const images = useImageStatus()
  const reducedMotion = useReducedMotion()

  const searchRef = useRef<HTMLInputElement>(null)
  const gridRef = useRef<HTMLDivElement>(null)
  const toneButton = useRef<HTMLButtonElement>(null)
  const addButton = useRef<HTMLButtonElement>(null)
  const tabRefs = useRef<(HTMLButtonElement | null)[]>([])

  const atLimit = !!set?.limits && (set?.emoji.length ?? 0) >= set.limits.emoji
  const showAdd = supported && canCreate && !empty

  useEffect(() => {
    searchRef.current?.focus({ preventScroll: true })
  }, [])

  const keyIndex = useMemo(
    () => new Map(grid.items.map((item, index) => [item.key, index])),
    [grid],
  )
  const setActive = (index: number | null, items = grid.items) =>
    setActivePosition(index === null ? null : { key: items[index]?.key ?? null, index })
  // The same emoji after a set change; if it went, the one now in its place,
  // which the position then follows.
  const keyed = active?.key != null ? keyIndex.get(active.key) : undefined
  const current =
    !active || !grid.items.length ? null : (keyed ?? Math.min(active.index, grid.items.length - 1))
  if (active?.key != null && current !== null && (keyed === undefined || keyed !== active.index))
    setActivePosition({ key: grid.items[current]!.key, index: current })
  const hovered = hoveredKey !== null ? (keyIndex.get(hoveredKey) ?? null) : null
  const menuIndex = menu ? keyIndex.get(menu.key) : undefined
  const menuItem = menuIndex !== undefined ? grid.items[menuIndex] : undefined
  const menuEmoji =
    menuItem?.kind === 'custom' && menuItem.emoji.id === menu?.emojiId ? menuItem.emoji : null
  const toneIndex = toneKey !== null ? keyIndex.get(toneKey) : undefined
  const toneItem = toneIndex !== undefined ? grid.items[toneIndex] : undefined

  // A menu or tone choice whose emoji went away (removed, or the set
  // reloaded) closes, and focus returns to the grid so keys stay in the picker.
  const [refocus, setRefocus] = useState(0)
  if ((menu && !menuEmoji) || (toneKey !== null && toneItem?.kind !== 'standard')) {
    setMenu(null)
    setTonePopover(null)
    setRefocus((count) => count + 1)
  }
  useEffect(() => {
    if (refocus) gridRef.current?.focus({ preventScroll: true })
  }, [refocus])

  // After Add emoji, the new emoji is under the keyboard position once the
  // set holds it (the event may arrive before or after the reply).
  const [revealNew, setRevealNew] = useState(0)
  if (pendingNew) {
    const index = grid.items.findIndex((item) => item.kind === 'custom' && item.name === pendingNew)
    if (index >= 0) {
      setPendingNew(null)
      setActivePosition({ key: grid.items[index]!.key, index })
      setRevealNew((count) => count + 1)
    }
  }
  useEffect(() => {
    if (!revealNew || current === null) return
    reveal(current)
    gridRef.current?.focus({ preventScroll: true })
    // Runs once per added emoji.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [revealNew])

  // A new search starts at the top with the first result under the keyboard
  // position; the live region says how many emoji match.
  const search = (value: string) => {
    setQuery(value.slice(0, SEARCH_MAX_LENGTH))
    setNotice('')
    setActivePosition({ key: null, index: 0 })
    setHovered(null)
    setScrollTop(0)
    if (gridRef.current) gridRef.current.scrollTop = 0
  }
  const announcement =
    notice ||
    (searching
      ? grid.items.length
        ? `${grid.items.length} emoji`
        : `No emoji match ${query.trim()}`
      : '')

  function reveal(index: number) {
    const element = gridRef.current
    const row = rowOf(grid, index)
    if (!element || !row) return
    const sectionFirst = grid.sectionStarts.includes(row.start)
    const top = sectionFirst ? row.top - HEADING : row.top
    const height = element.clientHeight || VIEWPORT
    let next = element.scrollTop
    if (top < next) next = top
    else if (row.top + row.height > next + height) next = row.top + row.height - height
    if (next !== element.scrollTop) {
      element.scrollTop = next
      setScrollTop(next)
    }
  }

  const choose = (item: PickerItem, toneOverride?: SkinTone) => {
    const chosen = choice(item, toneOverride ?? tone)
    if (user) rememberEmoji(server, user, recentKey(item))
    onChoose(chosen)
  }

  const currentTab = useMemo(() => {
    if (searching) return null
    let section = 0
    for (const row of grid.rows)
      if (row.kind === 'heading' && row.top <= scrollTop + 1) section = row.section
    return sections[section]?.tab ?? null
  }, [grid, scrollTop, searching, sections])

  function jumpTo(tab: string) {
    if (searching) search('')
    // The sections of the browse view, which a cleared search returns to.
    const target = layout(browsed)
    const index = browsed.findIndex((section) => section.tab === tab)
    const heading = target.rows.find((row) => row.kind === 'heading' && row.section === index)
    if (!heading) return
    requestAnimationFrame(() => {
      if (gridRef.current) gridRef.current.scrollTop = heading.top
    })
    setScrollTop(heading.top)
    const first = target.sectionStarts[index]!
    setActive(
      first < target.items.length && browsed[index]!.items.length ? first : null,
      target.items,
    )
  }

  const footerIndex =
    hovered ?? (focus === 'grid' || (focus === 'search' && searching) ? current : null)
  const footerItem = footerIndex !== null ? grid.items[footerIndex] : undefined

  const creatorName = (emoji: EmojiView) => {
    if (emoji.createdBy === user) return 'you'
    const member = view?.members.find((m) => m.id === emoji.createdBy)
    return member ? member.displayName || member.username : null
  }

  const cellLabel = (item: PickerItem, status?: ImageStatus) => {
    if (item.kind === 'standard') return spokenName(item, item.entry.skins ? tone : 0)
    const state =
      status === 'failed' ? ', image didn’t load' : status === 'loaded' ? '' : ', loading'
    return `:${item.name}:, ${serverName}${state}`
  }

  const cellId = (index: number) => `${id}-cell-${index}`

  // The rows in view, and always the keyboard position's row, so the
  // active descendant exists after the list is scrolled away from it.
  const currentRow = current !== null ? rowOf(grid, current) : undefined
  const visible = grid.rows.filter(
    (row) =>
      row === currentRow ||
      (row.top + row.height >= scrollTop - OVERSCAN && row.top <= scrollTop + VIEWPORT + OVERSCAN),
  )
  const noResultsText = useMemo(
    () => (empty ? noResults(query, custom) : ''),
    [empty, query, custom],
  )

  function onGridKey(event: React.KeyboardEvent) {
    const index = current ?? 0
    const item = grid.items[index]
    if (event.key === 'Enter' && event.shiftKey) {
      event.preventDefault()
      if (item?.kind === 'standard' && item.entry.skins) setTonePopover(item.key)
      return
    }
    if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) {
      event.preventDefault()
      if (item) openMenu(index)
      return
    }
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault()
      if (item) choose(item)
      return
    }
    const next = move(grid, index, event.key)
    if (next !== null) {
      event.preventDefault()
      setHovered(null)
      setActive(next)
      reveal(next)
      return
    }
    if (
      event.key.length === 1 &&
      /\S/.test(event.key) &&
      !event.ctrlKey &&
      !event.metaKey &&
      !event.altKey
    ) {
      // Typing a letter moves to Search and types it.
      event.preventDefault()
      search(query + event.key)
      searchRef.current?.focus()
    }
  }

  function openMenu(index: number) {
    const item = grid.items[index]
    if (!item) return
    setActive(index)
    reveal(index)
    if (item.kind === 'custom') setMenu({ key: item.key, emojiId: item.emoji.id })
    else if (item.entry.skins) setTonePopover(item.key)
  }

  const cellPosition = (index: number) => {
    const row = rowOf(grid, index)
    if (!row) return { left: 16, top: 97 }
    const column = index - row.start
    return { left: 16 + column * 40, top: 97 + row.top - scrollTop }
  }

  const backToGrid = () => gridRef.current?.focus({ preventScroll: true })

  const announce = (text: string) => {
    // A repeated message is announced again.
    setNotice('')
    requestAnimationFrame(() => setNotice(text))
  }

  return (
    <div
      className="emoji-picker"
      role="dialog"
      aria-label={label}
      onKeyDown={(event) => {
        // Keys used here never reach the window's voice shortcuts.
        event.stopPropagation()
        if (event.key !== 'Escape' || event.defaultPrevented) return
        event.preventDefault()
        if (toneMenu) {
          setToneMenu(false)
          toneButton.current?.focus()
        } else onClose()
      }}
    >
      <div className="emoji-picker-top">
        <label className="emoji-search">
          <Search size={14} aria-hidden="true" />
          <span className="sr-only">Search emoji</span>
          <input
            ref={searchRef}
            type="text"
            placeholder="Search emoji"
            autoComplete="off"
            spellCheck={false}
            value={query}
            maxLength={SEARCH_MAX_LENGTH}
            aria-controls={`${id}-grid`}
            aria-activedescendant={searching && current !== null ? cellId(current) : undefined}
            onFocus={() => setFocus('search')}
            onChange={(event) => search(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'ArrowDown' && grid.items.length) {
                event.preventDefault()
                if (current === null) setActive(0)
                gridRef.current?.focus()
              } else if (event.key === 'Enter') {
                event.preventDefault()
                const first = grid.items[searching ? (current ?? 0) : -1]
                if (first) choose(first)
              }
            }}
          />
          {query && (
            <button
              type="button"
              className="emoji-search-clear"
              tabIndex={-1}
              aria-label="Clear search"
              onClick={() => {
                search('')
                searchRef.current?.focus()
              }}
            >
              <X size={14} aria-hidden="true" />
            </button>
          )}
        </label>
        <button
          ref={toneButton}
          type="button"
          className="emoji-tone-button"
          aria-label="Default skin tone"
          title="Default skin tone"
          aria-haspopup="menu"
          aria-expanded={toneMenu}
          onFocus={() => setFocus('other')}
          onClick={() => setToneMenu((open) => !open)}
        >
          <span aria-hidden="true">{wave(tone)}</span>
        </button>
      </div>
      <div className="emoji-tabs" role="tablist" aria-label="Emoji categories">
        {tabs.map((tab, index) => (
          <button
            key={tab.id}
            ref={(element) => {
              tabRefs.current[index] = element
            }}
            type="button"
            role="tab"
            className="emoji-tab"
            aria-label={tab.label}
            title={tab.label}
            aria-selected={currentTab === tab.id}
            aria-controls={`${id}-grid`}
            tabIndex={index === Math.min(tabFocus, tabs.length - 1) ? 0 : -1}
            onFocus={() => {
              setFocus('other')
              setTabFocus(index)
            }}
            onClick={() => jumpTo(tab.id)}
            onKeyDown={(event) => {
              const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0
              const to =
                event.key === 'Home'
                  ? 0
                  : event.key === 'End'
                    ? tabs.length - 1
                    : step
                      ? (index + step + tabs.length) % tabs.length
                      : null
              if (to === null) return
              event.preventDefault()
              setTabFocus(to)
              tabRefs.current[to]?.focus()
            }}
          >
            {tab.id === 'custom' ? (
              <span className="emoji-tab-server" aria-hidden="true">
                {initials(serverName).slice(0, 1)}
              </span>
            ) : tab.id === 'recent' ? (
              <Clock size={14} aria-hidden="true" />
            ) : (
              <span aria-hidden="true">{tab.icon}</span>
            )}
          </button>
        ))}
      </div>
      <div
        ref={gridRef}
        id={`${id}-grid`}
        className="emoji-grid"
        role="grid"
        aria-label="Emoji"
        aria-rowcount={grid.rows.length}
        tabIndex={grid.items.length ? 0 : -1}
        aria-activedescendant={current !== null ? cellId(current) : undefined}
        onFocus={(event) => {
          if (event.target !== event.currentTarget) return
          setFocus('grid')
          if (current === null && grid.items.length) {
            const first = visible.find((row) => row.kind === 'cells')
            setActive(first?.kind === 'cells' ? first.start : 0)
          }
        }}
        onBlur={() => setFocus('other')}
        onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
        onKeyDown={onGridKey}
        onMouseLeave={() => setHovered(null)}
      >
        {empty ? (
          <p className="emoji-no-results">{noResultsText}</p>
        ) : (
          <div className="emoji-grid-body" style={{ height: grid.height }} role="presentation">
            {visible.map((row) =>
              row.kind === 'heading' ? (
                <div
                  key={`h${row.section}`}
                  role="row"
                  aria-rowindex={grid.rows.indexOf(row) + 1}
                  className="emoji-heading"
                  style={{ top: row.top }}
                >
                  <span role="rowheader">{sections[row.section]!.title}</span>
                </div>
              ) : row.kind === 'empty' ? (
                <div
                  key={`e${row.section}`}
                  role="row"
                  aria-rowindex={grid.rows.indexOf(row) + 1}
                  className="emoji-section-empty"
                  style={{ top: row.top }}
                >
                  <span role="gridcell">{row.text}</span>
                </div>
              ) : (
                <div
                  key={`r${row.start}`}
                  role="row"
                  aria-rowindex={grid.rows.indexOf(row) + 1}
                  className="emoji-row"
                  style={{ top: row.top }}
                >
                  {row.items.map((item, column) => {
                    const index = row.start + column
                    const status = item.kind === 'custom' ? images.status(item.emoji.id) : undefined
                    return (
                      <div
                        key={item.key}
                        id={cellId(index)}
                        role="gridcell"
                        aria-selected={index === current}
                        aria-label={cellLabel(item, status)}
                        className="emoji-cell"
                        data-active={
                          index === current &&
                          (focus === 'grid' || menuIndex === index || toneIndex === index)
                            ? ''
                            : undefined
                        }
                        data-current={index === current ? '' : undefined}
                        onMouseEnter={() => setHovered(item.key)}
                        onMouseDown={(event) => event.preventDefault()}
                        onClick={() => {
                          setActive(index)
                          choose(item)
                        }}
                        onContextMenu={(event) => {
                          event.preventDefault()
                          gridRef.current?.focus({ preventScroll: true })
                          openMenu(index)
                        }}
                      >
                        {item.kind === 'custom' ? (
                          <CustomEmojiImage
                            emoji={item.emoji}
                            size={28}
                            still={reducedMotion}
                            status={status}
                            onStatus={(next) => images.set(item.emoji.id, next)}
                          />
                        ) : (
                          <span className="emoji-char" aria-hidden="true">
                            {item.emoji}
                          </span>
                        )}
                      </div>
                    )
                  })}
                </div>
              ),
            )}
          </div>
        )}
      </div>
      <footer className="emoji-picker-footer">
        <Footer
          item={footerItem}
          tone={tone}
          toneMenu={toneMenu}
          serverName={serverName}
          creator={footerItem?.kind === 'custom' ? creatorName(footerItem.emoji) : null}
          status={footerItem?.kind === 'custom' ? images.status(footerItem.emoji.id) : undefined}
          still={reducedMotion}
          onStatus={images.set}
          enterHint={focus === 'search' && searching}
          idle={
            showAdd && atLimit && set?.limits
              ? `${serverName} is at its limit of ${set.limits.emoji.toLocaleString('en-US')} emoji.`
              : hint
          }
          hideIdle={empty}
        />
        {showAdd && (
          <button
            ref={addButton}
            type="button"
            className="emoji-add button secondary"
            disabled={loading}
            onFocus={() => setFocus('other')}
            onClick={() => setDialog(atLimit ? { kind: 'limit' } : { kind: 'add' })}
          >
            Add emoji
          </button>
        )}
      </footer>
      <span className="sr-only" role="status" aria-live="polite">
        {announcement}
      </span>
      {toneMenu && (
        <DefaultToneMenu
          tone={tone}
          onChoose={(next) => {
            if (user) setDefaultSkinTone(server, user, next)
            setToneMenu(false)
            toneButton.current?.focus()
          }}
          onClose={() => {
            setToneMenu(false)
            toneButton.current?.focus()
          }}
          anchor={toneButton.current}
        />
      )}
      {toneItem?.kind === 'standard' && toneIndex !== undefined && (
        <OneTimeTone
          item={toneItem}
          tone={tone}
          position={cellPosition(toneIndex)}
          onChoose={(chosen) => {
            setTonePopover(null)
            choose(toneItem, chosen)
          }}
          onClose={() => {
            setTonePopover(null)
            backToGrid()
          }}
        />
      )}
      {menuEmoji && menuIndex !== undefined && (
        <EmojiMenu
          emoji={menuEmoji}
          position={cellPosition(menuIndex)}
          canRemove={canCreate && !!user && menuEmoji.createdBy === user}
          onCopy={() => {
            setMenu(null)
            backToGrid()
            const text = `:${menuEmoji.name}:`
            // The design has no feedback for a failed copy (see the task notes).
            void navigator.clipboard?.writeText(text).then(
              () => announce(`Copied ${text}`),
              () => {},
            )
          }}
          onRemove={() => {
            setMenu(null)
            setDialog({ kind: 'remove', emoji: menuEmoji })
          }}
          onClose={() => {
            setMenu(null)
            backToGrid()
          }}
        />
      )}
      {dialog?.kind === 'add' && set && (
        <AddEmojiDialog
          server={server}
          serverName={serverName}
          set={set}
          canCreate={canCreate}
          onClose={(added) => {
            setDialog(null)
            if (added) {
              search('')
              setPendingNew(added.name)
            } else addButton.current?.focus()
          }}
        />
      )}
      {dialog?.kind === 'limit' && set?.limits && (
        <LimitDialog
          serverName={serverName}
          limit={set.limits.emoji}
          onClose={() => {
            setDialog(null)
            addButton.current?.focus()
          }}
        />
      )}
      {dialog?.kind === 'remove' && (
        <RemoveEmojiDialog
          server={server}
          emoji={dialog.emoji}
          onClose={(removed) => {
            setDialog(null)
            if (removed) announce(`:${dialog.emoji.name}: removed`)
            backToGrid()
          }}
        />
      )}
    </div>
  )
}

function Footer({
  item,
  tone,
  toneMenu,
  serverName,
  creator,
  status,
  still,
  onStatus,
  enterHint,
  idle,
  hideIdle,
}: {
  item: PickerItem | undefined
  tone: SkinTone
  toneMenu: boolean
  serverName: string
  creator: string | null
  status: ImageStatus | undefined
  still: boolean
  onStatus: (id: string, status: ImageStatus) => void
  enterHint: boolean
  idle: string
  hideIdle: boolean
}) {
  if (toneMenu)
    return <p className="emoji-footer-hint">Applies to every emoji that has skin tones.</p>
  if (!item) return hideIdle ? <span /> : <p className="emoji-footer-hint">{idle}</p>
  const detail =
    item.kind === 'custom'
      ? status === 'failed'
        ? `Image didn’t load. Choosing it still inserts :${item.name}:.`
        : [serverName, creator && `Added by ${creator}`, enterHint && 'Enter to choose']
            .filter(Boolean)
            .join(' · ')
      : item.entry.skins
        ? 'Shift+Enter or right-click for other skin tones'
        : enterHint
          ? 'Enter to choose'
          : ''
  return (
    <div className="emoji-footer-item" aria-hidden="true">
      <span className="emoji-footer-preview">
        {item.kind === 'custom' ? (
          <CustomEmojiImage
            emoji={item.emoji}
            size={32}
            still={still}
            status={status}
            onStatus={(next) => onStatus(item.emoji.id, next)}
          />
        ) : (
          withTone(item.entry, item.entry.skins ? tone : 0)
        )}
      </span>
      <span className="emoji-footer-text">
        <strong>:{item.name}:</strong>
        {detail && <span>{detail}</span>}
      </span>
    </div>
  )
}

function DefaultToneMenu({
  tone,
  onChoose,
  onClose,
  anchor,
}: {
  tone: SkinTone
  onChoose: (tone: SkinTone) => void
  onClose: () => void
  anchor: HTMLElement | null
}) {
  const menu = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    menu.current?.querySelector<HTMLButtonElement>('[aria-checked="true"]')?.focus()
  }, [])
  useDismiss(menu, onClose, anchor)
  return (
    <div
      ref={menu}
      className="emoji-tone-menu"
      role="menu"
      aria-label="Default skin tone"
      onKeyDown={(event) => {
        const items = Array.from(menu.current?.querySelectorAll('button') ?? [])
        const at = items.indexOf(document.activeElement as HTMLButtonElement)
        const next =
          event.key === 'ArrowDown'
            ? (at + 1) % items.length
            : event.key === 'ArrowUp'
              ? (at + items.length - 1) % items.length
              : event.key === 'Home'
                ? 0
                : event.key === 'End'
                  ? items.length - 1
                  : null
        if (event.key === 'Tab') {
          event.preventDefault()
          onClose()
        }
        if (next === null) return
        event.preventDefault()
        items[next]?.focus()
      }}
    >
      <p className="emoji-menu-title" aria-hidden="true">
        Default skin tone
      </p>
      {skinToneNames.map((name, index) => (
        <button
          key={name}
          type="button"
          role="menuitemradio"
          aria-checked={index === tone}
          tabIndex={-1}
          onClick={() => onChoose(index as SkinTone)}
        >
          <span aria-hidden="true">{wave(index as SkinTone)}</span>
          {name}
          {index === tone && (
            <svg className="emoji-check" viewBox="0 0 16 16" aria-hidden="true">
              <path d="M3 8.5l3 3 7-7" />
            </svg>
          )}
        </button>
      ))}
    </div>
  )
}

function OneTimeTone({
  item,
  tone,
  position,
  onChoose,
  onClose,
}: {
  item: StandardItem
  tone: SkinTone
  position: { left: number; top: number }
  onChoose: (tone: SkinTone) => void
  onClose: () => void
}) {
  const popover = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    popover.current?.querySelectorAll('button')[tone]?.focus()
    // Focus starts on the default tone once.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])
  useDismiss(popover, onClose)
  // Above the cell, or below it near the top of the grid.
  const above = position.top - 60
  const top = above >= 56 ? above : position.top + 44
  const left = Math.min(Math.max(12, position.left - 4), 352 - 12 - 256)
  return (
    <div
      ref={popover}
      className="emoji-tone-popover"
      role="menu"
      aria-label={`Skin tone for :${item.name}:`}
      style={{ top, left }}
      onKeyDown={(event) => {
        const items = Array.from(popover.current?.querySelectorAll('button') ?? [])
        const at = items.indexOf(document.activeElement as HTMLButtonElement)
        const next =
          event.key === 'ArrowRight' || event.key === 'ArrowDown'
            ? (at + 1) % items.length
            : event.key === 'ArrowLeft' || event.key === 'ArrowUp'
              ? (at + items.length - 1) % items.length
              : null
        if (event.key === 'Escape') {
          event.preventDefault()
          onClose()
          return
        }
        if (event.key === 'Tab') {
          event.preventDefault()
          onClose()
          return
        }
        if (next === null) return
        event.preventDefault()
        items[next]?.focus()
      }}
    >
      {skinToneNames.map((name, index) => (
        <button
          key={name}
          type="button"
          role="menuitem"
          tabIndex={-1}
          aria-label={spokenName(item, index as SkinTone)}
          data-current={index === tone ? '' : undefined}
          onClick={() => onChoose(index as SkinTone)}
        >
          <span aria-hidden="true">{withTone(item.entry, index as SkinTone)}</span>
        </button>
      ))}
    </div>
  )
}

function useReducedMotion() {
  const query = '(prefers-reduced-motion: reduce)'
  const [reduced, setReduced] = useState(() => !!globalThis.matchMedia?.(query).matches)
  useEffect(() => {
    const media = globalThis.matchMedia?.(query)
    if (!media) return
    const update = () => setReduced(media.matches)
    media.addEventListener?.('change', update)
    return () => media.removeEventListener?.('change', update)
  }, [])
  return reduced
}
