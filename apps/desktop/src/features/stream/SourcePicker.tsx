import { AppWindow, Check, X } from 'lucide-react'
import { useEffect, useMemo, useRef, useState } from 'react'
import * as api from './api'
import './stream.css'

const qualities = {
  '1080p60': '1080p · 60 FPS',
  '1080p30': '1080p · 30 FPS',
  '720p30': '720p · 30 FPS',
}
const tabs = { display: 'Screens', window: 'Windows' }
type Tab = keyof typeof tabs

function preferences(key: string) {
  try {
    const { preset, cursor } = JSON.parse(localStorage.getItem(key) ?? '{}')
    if (
      typeof preset === 'string' &&
      Object.hasOwn(qualities, preset) &&
      typeof cursor === 'boolean'
    ) {
      return { preset, cursor }
    }
  } catch {
    // Storage can be unavailable or contain a damaged preference.
  }
  return { preset: '1080p30', cursor: true }
}

// Two captures at most. Changing tabs or refreshing unmounts this list, so
// completed captures can never be attached to a new choice with a reused ID.
function Thumbnails({
  items,
  selected,
  select,
}: {
  items: api.Source[]
  selected: string
  select: (id: string) => void
}) {
  const [images, setImages] = useState<Record<string, string | null>>({})
  useEffect(() => {
    let live = true
    const queue = items.values()
    async function load() {
      while (live) {
        const next = queue.next()
        if (next.done) return
        const { id } = next.value
        const url = await api.preview(id).catch(() => null)
        if (live) setImages((previous) => ({ ...previous, [id]: url }))
      }
    }
    void load()
    void load()
    return () => {
      live = false
    }
  }, [items])
  return items.map(({ id, label, detail, icon, kind }) => {
    const image = images[id]
    return (
      <label key={id} className="stream-tile" title={label + ' · ' + detail}>
        <input
          type="radio"
          name="source"
          aria-label={label + ', ' + detail}
          aria-description={image === null ? 'Preview unavailable' : undefined}
          checked={selected === id}
          onChange={() => select(id)}
        />
        <span className="stream-preview" aria-hidden="true">
          {image ? <img alt="" src={image} /> : image === null ? 'Preview unavailable' : 'Loading…'}
        </span>
        {selected === id && <Check size={18} className="stream-check" aria-hidden="true" />}
        <span className="stream-caption">
          {kind === 'window' &&
            (icon ? <img alt="" src={icon} /> : <AppWindow size={26} aria-hidden="true" />)}
          <span>
            <strong>{label}</strong>
            <small>{detail}</small>
          </span>
        </span>
      </label>
    )
  })
}

export function SourcePicker({
  server,
  channel,
  allowed,
  close,
}: {
  server: string
  channel: string
  allowed: boolean
  close: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const storageKey = 'sideband.share.' + server
  const [options, setOptions] = useState(() => preferences(storageKey))
  const [items, setItems] = useState<api.Source[]>([])
  const [tab, setTab] = useState<Tab>('display')
  const [selected, setSelected] = useState('')
  const [loading, setLoading] = useState(true)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [permission, setPermission] = useState(false)
  const [revision, setRevision] = useState(0)
  useEffect(() => {
    const node = dialog.current
    node?.showModal()
    return () => node?.close()
  }, [])
  useEffect(() => {
    let live = true
    void api
      .sources()
      .then((sources) => {
        if (live) setItems(sources)
      })
      .catch((e) => {
        if (!live) return
        if (e?.code === 'screen_recording') setPermission(true)
        else setError(api.message(e))
      })
      .finally(() => {
        if (live) setLoading(false)
      })
    return () => {
      live = false
    }
  }, [revision])

  const portal = items[0]?.kind === 'portal' ? items[0] : null
  const choices = useMemo(() => items.filter((s) => s.kind === tab), [items, tab])
  const source = portal?.id === selected ? portal : choices.find((s) => s.id === selected)

  function changeTab(next: Tab) {
    if (next === tab) return
    setSelected('')
    setError('')
    setTab(next)
  }
  function refresh() {
    setLoading(true)
    setPermission(false)
    setError('')
    setSelected('')
    setItems([])
    setRevision((r) => r + 1)
  }
  async function share() {
    if (!allowed || !source || busy || loading) return
    setBusy(true)
    setError('')
    try {
      await api.start(server, channel, source.id, options.preset, options.cursor)
    } catch (e) {
      setError(api.message(e))
      setBusy(false)
      return
    }
    try {
      localStorage.setItem(storageKey, JSON.stringify(options))
    } catch {
      // A successful share must not fail if preferences cannot be saved.
    }
    close()
  }
  const reload = (
    <button className="button secondary" disabled={loading || busy} onClick={refresh}>
      Refresh
    </button>
  )
  return (
    <dialog
      ref={dialog}
      className="stream-picker"
      aria-labelledby="stream-title"
      onCancel={(e) => {
        e.preventDefault()
        if (!busy) close()
      }}
    >
      <header>
        <h2 id="stream-title">Choose what to share</h2>
        <button type="button" aria-label="Close screen picker" onClick={close} disabled={busy}>
          <X size={16} />
        </button>
      </header>
      <p>Only video is shared. Voice settings control your microphone.</p>
      {permission ? (
        <div className="stream-permission">
          <div role="alert">
            <strong>Screen Recording access needed</strong>
            <p>
              Allow Sideband in System Settings → Privacy &amp; Security → Screen &amp; System Audio
              Recording. Then reopen Sideband if prompted and refresh.
            </p>
          </div>
          {reload}
        </div>
      ) : (
        <>
          {!portal && (
            <div className="stream-tabs">
              <div role="tablist" aria-label="Source type">
                {(['display', 'window'] as const).map((kind) => (
                  <button
                    key={kind}
                    role="tab"
                    id={'stream-tab-' + kind}
                    aria-controls="stream-choices"
                    aria-selected={kind === tab}
                    tabIndex={kind === tab ? 0 : -1}
                    disabled={busy || loading}
                    onClick={() => changeTab(kind)}
                    onKeyDown={(e) => {
                      if (!['ArrowRight', 'ArrowLeft', 'Home', 'End'].includes(e.key)) return
                      e.preventDefault()
                      const next =
                        e.key === 'Home'
                          ? 'display'
                          : e.key === 'End'
                            ? 'window'
                            : tab === 'display'
                              ? 'window'
                              : 'display'
                      changeTab(next)
                      document.getElementById('stream-tab-' + next)?.focus()
                    }}
                  >
                    {tabs[kind]}
                  </button>
                ))}
              </div>
              {reload}
            </div>
          )}
          <div
            id="stream-choices"
            role={portal ? undefined : 'tabpanel'}
            aria-labelledby={portal ? undefined : 'stream-tab-' + tab}
          >
            {loading ? (
              <p role="status">Loading screens and windows…</p>
            ) : !portal && !choices.length ? (
              !error && (
                <p role="status">
                  <strong>No {tabs[tab].toLowerCase()} available</strong>
                  {tab === 'window' && <span>Open a window, then select Refresh.</span>}
                </p>
              )
            ) : (
              <fieldset
                disabled={busy || !allowed}
                className="stream-sources"
                data-kind={portal ? 'portal' : tab}
                aria-label={portal ? 'Source' : tabs[tab]}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault()
                    void share()
                  }
                }}
              >
                {portal ? (
                  <label className="stream-portal">
                    <input
                      type="radio"
                      name="source"
                      checked={selected === portal.id}
                      onChange={() => setSelected(portal.id)}
                    />
                    <span>
                      <strong>{portal.label}</strong>
                      <span>
                        Select Share to choose and approve a screen or window in the system dialog.
                      </span>
                    </span>
                  </label>
                ) : (
                  <Thumbnails key={tab} items={choices} selected={selected} select={setSelected} />
                )}
              </fieldset>
            )}
          </div>
        </>
      )}
      {error && <p role="alert">{error}</p>}
      {!allowed && <p role="alert">Sharing is unavailable. Join voice with STREAM permission.</p>}
      <footer>
        <label>
          Quality
          <select
            value={options.preset}
            onChange={(e) => setOptions({ ...options, preset: e.target.value })}
            disabled={busy}
          >
            {Object.entries(qualities).map(([value, title]) => (
              <option key={value} value={value}>
                {title}
              </option>
            ))}
          </select>
        </label>
        <label>
          <input
            type="checkbox"
            checked={options.cursor}
            onChange={(e) => setOptions({ ...options, cursor: e.target.checked })}
            disabled={busy}
          />
          Show cursor
        </label>
        <button className="button secondary" onClick={close} disabled={busy}>
          Cancel
        </button>
        <button
          className="button primary"
          disabled={!allowed || !source || busy || loading}
          onClick={() => void share()}
        >
          {busy ? 'Starting…' : 'Share'}
        </button>
      </footer>
    </dialog>
  )
}
