import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { Search, X } from 'lucide-react'
import { searchGifs, type Gif } from './api'
import { GifMedia } from './GifMedia'

function Results({
  server,
  query,
  clear,
  choose,
  restore,
}: {
  server: string
  query: string
  clear: () => void
  choose: (gif: Gif, play: boolean) => void
  restore?: string
}) {
  const [results, setResults] = useState<Gif[] | null>()
  const [attempt, retry] = useState(0)
  const grid = useRef<HTMLDivElement>(null)
  useEffect(() => {
    let current = true
    const timer = setTimeout(
      () => {
        void searchGifs(server, query).then(
          (items) => {
            if (current) setResults(items)
          },
          () => {
            if (current) setResults(null)
          },
        )
      },
      query ? 300 : 0,
    )
    return () => {
      current = false
      clearTimeout(timer)
    }
  }, [server, query, attempt])
  useLayoutEffect(() => {
    const index = results?.findIndex((x) => x.id === restore) ?? -1
    if (index >= 0)
      grid.current?.querySelectorAll<HTMLButtonElement>('.gif-result-open')[index]?.focus()
  }, [restore, results])
  if (results === undefined)
    return (
      <div className="gif-empty" role="status">
        Loading GIFs…
      </div>
    )
  if (!results?.length)
    return (
      <div className="gif-empty" role="status">
        {results ? 'No GIFs found' : 'Gifbox couldn’t load'}
        <button
          type="button"
          className="button secondary"
          onClick={() => {
            if (results && query) clear()
            else {
              setResults(undefined)
              retry((n) => n + 1)
            }
          }}
        >
          {results && query ? 'Clear search' : 'Try again'}
        </button>
      </div>
    )
  return (
    <div
      ref={grid}
      className="gif-grid"
      onKeyDown={(e) => {
        const by = (
          { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -3, ArrowDown: 3 } as Record<string, number>
        )[e.key]
        if (!by) return
        const cells = Array.from(
          e.currentTarget.querySelectorAll<HTMLButtonElement>('.gif-result-open'),
        )
        const i = cells.indexOf(e.target as HTMLButtonElement)
        if (i >= 0) {
          e.preventDefault()
          cells[i + by]?.focus()
        }
      }}
    >
      {results.map((gif) => (
        <GifMedia
          key={gif.id}
          server={server}
          {...gif}
          mode="result"
          choose={(play) => choose(gif, play)}
        />
      ))}
    </div>
  )
}

export function GifPicker({
  server,
  disabled,
  onAdd,
}: {
  server: string
  disabled: boolean
  onAdd: (gif: Gif) => void
}) {
  const [anchor, setAnchor] = useState<HTMLButtonElement | null>(null)
  if (disabled && anchor) setAnchor(null)
  return (
    <>
      <button
        type="button"
        className="compose-tool"
        aria-haspopup="dialog"
        aria-expanded={!!anchor}
        disabled={disabled}
        onClick={(e) => setAnchor(e.currentTarget)}
      >
        GIF
      </button>
      {anchor &&
        !disabled &&
        createPortal(
          <Picker
            server={server}
            anchor={anchor}
            close={() => {
              setAnchor(null)
              anchor.focus()
            }}
            add={(gif) => {
              setAnchor(null)
              onAdd(gif)
            }}
          />,
          document.body,
        )}
    </>
  )
}

function Picker({
  server,
  anchor,
  close,
  add,
}: {
  server: string
  anchor: HTMLButtonElement
  close: () => void
  add: (gif: Gif) => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const search = useRef<HTMLInputElement>(null)
  const back = useRef<HTMLButtonElement>(null)
  const [query, setQuery] = useState('')
  const [selection, select] = useState<{ gif: Gif; play: boolean }>()
  const [ready, setReady] = useState(false)
  const [restore, setRestore] = useState<string>()
  useLayoutEffect(() => {
    const panel = dialog.current!
    function position() {
      const rect = (anchor.closest('form') ?? anchor).getBoundingClientRect()
      panel.style.right = Math.max(8, Math.min(innerWidth - rect.right, innerWidth - 440)) + 'px'
      panel.style.bottom =
        Math.max(8, Math.min(innerHeight - rect.top + 8, innerHeight - 300)) + 'px'
      panel.style.maxHeight = Math.max(284, rect.top - 16) + 'px'
    }
    position()
    panel.showModal()
    search.current?.focus()
    window.addEventListener('resize', position)
    return () => {
      window.removeEventListener('resize', position)
      panel.close()
    }
  }, [anchor])
  useLayoutEffect(() => {
    if (selection) back.current?.focus()
    else if (!restore) search.current?.focus()
  }, [selection, restore])
  const returnToResults = () => {
    setReady(false)
    setRestore(selection?.gif.id)
    select(undefined)
  }
  return (
    <dialog
      ref={dialog}
      className="gif-picker"
      aria-label="GIFs"
      onCancel={(e) => {
        e.stopPropagation()
        e.preventDefault()
        if (selection) returnToResults()
        else close()
      }}
      onKeyDown={(e) => {
        e.stopPropagation()
        if (e.key === 'Enter' && e.target === search.current) e.preventDefault()
      }}
      onPaste={(e) => e.stopPropagation()}
      onDrop={(e) => {
        e.preventDefault()
        e.stopPropagation()
      }}
      onDragOver={(e) => {
        e.preventDefault()
        e.stopPropagation()
      }}
      onPointerDown={(e) => {
        if (e.target !== e.currentTarget) return
        const r = e.currentTarget.getBoundingClientRect()
        if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom)
          close()
      }}
    >
      <header>
        <h3>GIFs</h3>
        <small>via Gifbox</small>
        <button type="button" className="icon-button" aria-label="Close GIFs" onClick={close}>
          <X size={18} />
        </button>
      </header>
      {selection && (
        <>
          <GifMedia
            server={server}
            {...selection.gif}
            mode="preview"
            onReady={setReady}
            start={selection.play}
          />
          <footer>
            <button type="button" ref={back} className="button secondary" onClick={returnToResults}>
              Back
            </button>
            <button
              type="button"
              className="button primary"
              disabled={!ready}
              onClick={() => add(selection.gif)}
            >
              Add to message
            </button>
          </footer>
        </>
      )}
      <div className="gif-results" hidden={!!selection}>
        <label className="gif-search">
          <Search size={18} />
          <input
            ref={search}
            type="search"
            aria-label="Search GIFs"
            placeholder="Search GIFs"
            value={query}
            maxLength={100}
            onChange={(e) => {
              setRestore(undefined)
              setQuery(e.target.value)
            }}
            onKeyDown={(e) => {
              if (e.key === 'ArrowDown') {
                e.preventDefault()
                dialog.current?.querySelector<HTMLButtonElement>('.gif-result-open')?.focus()
              }
            }}
          />
        </label>
        <Results
          key={query.trim()}
          query={query.trim()}
          server={server}
          clear={() => {
            setQuery('')
            search.current?.focus()
          }}
          restore={selection ? undefined : restore}
          choose={(gif, play) => select({ gif, play })}
        />
        <small>Your server sends search terms to Gifbox.</small>
      </div>
    </dialog>
  )
}
