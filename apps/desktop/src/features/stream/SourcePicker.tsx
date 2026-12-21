import { AppWindow, Check, Volume2, VolumeX, X } from 'lucide-react'
import { useEffect, useMemo, useRef, useState } from 'react'
import { replaceShare, startSharing } from './store'
import * as api from './api'
import './stream.css'

import { openDiagnostics } from '../diagnostics/api'
import { ShareQuality } from './QualityMenu'

function SoundChoice({
  available,
  enabled,
  toggle,
  windowName,
  switching,
  busy,
}: {
  available: boolean
  enabled: boolean
  toggle: (enabled: boolean) => void
  switching?: boolean
  windowName?: string | null
  busy: boolean
}) {
  const scope = windowName === undefined ? 'Computer audio' : windowName || 'Window’s app'
  const hint =
    switching && !available
      ? 'Choose a source to check what people could hear.'
      : !available
        ? 'Sideband can’t exclude its own audio here. You can still share video.'
        : !enabled && !switching
          ? 'Only video will be shared. Your microphone settings won’t change.'
          : windowName === undefined
            ? 'Includes notifications, calls and apps on all displays. Excludes Sideband.'
            : windowName
              ? 'Other ' +
                windowName +
                ' windows may be heard. Sideband and other apps are excluded.'
              : 'Other windows of the same app may be heard. Sideband is excluded.'
  return (
    <div className="share-sound-choice">
      <label>
        Share sound
        <input
          type="checkbox"
          className="settings-switch"
          role="switch"
          aria-describedby="sound-scope"
          checked={available && enabled}
          disabled={!available || busy}
          onChange={(e) => toggle(e.currentTarget.checked)}
        />
      </label>
      {available && (
        <strong data-on={enabled || undefined} title={scope}>
          {enabled ? <Volume2 size={20} /> : <VolumeX size={20} />}
          <span>{scope}</span>
        </strong>
      )}
      <p id="sound-scope" aria-live="polite">
        {hint}
      </p>
    </div>
  )
}

const tabs = { display: 'Screens', window: 'Windows' }
type Tab = keyof typeof tabs

function preferences(key: string) {
  try {
    const { preset, cursor } = JSON.parse(localStorage.getItem(key) ?? '{}')
    if (
      typeof preset === 'string' &&
      /^(720p30|1080p(30|60)|1440p(30|60))$/.test(preset) &&
      typeof cursor === 'boolean'
    ) {
      return { preset: preset as api.Preset, cursor }
    }
  } catch {
    // Storage can be unavailable or contain a damaged preference.
  }
  return { preset: null, cursor: true }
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
  previous,
  failed,
}: {
  previous?: api.Share
  failed?: (source: string) => void
  server: string
  channel: string
  allowed: boolean
  close: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const storageKey = 'sideband.share.' + server
  const [options, setOptions] = useState(() => preferences(storageKey))
  const [items, setItems] = useState<api.Source[]>([])
  const [tab, setTab] = useState<Tab>(previous && !previous.display ? 'window' : 'display')
  const [selected, setSelected] = useState('')
  const [loading, setLoading] = useState(true)
  const [busy, setBusy] = useState(false)
  const cancelling = useRef(false)
  function cancel() {
    if (!busy) {
      close()
      return
    }
    if (previous && !cancelling.current) {
      cancelling.current = true
      void api.cancelChange(previous.id).catch(() => {
        cancelling.current = false
      })
    }
  }
  const [error, setError] = useState('')
  // A fresh picker owns this choice. Never save it with quality and cursor.
  const [freshSound, setFreshSound] = useState(true)
  const [consent, setConsent] = useState('')
  const [muted, setMuted] = useState(false)
  function select(id: string) {
    setSelected(id)
    setConsent('')
  }
  const [permission, setPermission] = useState(false)
  const [request, setRequest] = useState<{ retry?: string } | null>(null)
  const retrying = loading && !!request?.retry
  const footer = useRef<HTMLElement>(null)
  useEffect(() => {
    if (!loading && request?.retry && document.activeElement === document.body) {
      const target = footer.current?.querySelector<HTMLButtonElement>(
        'button:not(:disabled, [aria-disabled])',
      )
      target?.focus()
    }
  }, [loading, request])
  useEffect(() => {
    const node = dialog.current
    node?.showModal()
    return () => node?.close()
  }, [])
  useEffect(() => {
    let live = true
    void api
      .sources(server, !!request, request?.retry, previous?.id)
      .then((sources) => {
        if (!live) return
        setItems(sources)
        if (request?.retry) {
          const match = sources.find((item) => item.reselected)
          select(match?.id ?? '')
          if (!match) setError('That source is no longer available. Choose another one.')
        }
      })
      .catch((e) => {
        if (!live) return
        setItems([])
        select('')
        if (e?.code === 'screen_recording') setPermission(true)
        else setError(api.message(e))
      })
      .finally(() => {
        if (live) setLoading(false)
      })
    return () => {
      live = false
    }
  }, [request, server, previous?.id])

  const portal = items[0]?.kind === 'portal' ? items[0] : null
  const choices = useMemo(() => items.filter((s) => s.kind === tab), [items, tab])
  const source = portal?.id === selected ? portal : choices.find((s) => s.id === selected)

  const soundAvailable = source?.sound ?? (!previous && choices.some((item) => item.sound))
  const same = !!(source?.keepSound && previous?.resumeSound && !muted)
  const sound = previous ? !!(source?.sound && (same || consent === source.id)) : freshSound
  function setSound(enabled: boolean) {
    if (!previous) {
      setFreshSound(enabled)
      return
    }
    if (!enabled) setMuted(true)
    setConsent(enabled ? selected : '')
  }
  const name = source?.label.split(' · ')[0]
  const summary = !source
    ? 'Cancel keeps your current share paused.'
    : !sound
      ? 'Resume ' + name + ' without sound.'
      : same
        ? 'Same app. ' + name + ' sound stays on.'
        : tab === 'display'
          ? 'Resume with computer audio.'
          : 'Resume with ' + name + ' sound.'
  const available = source?.quality.available ?? []
  const saved = options.preset
  const suggestion = source?.quality.recommended
  const recommended = suggestion && available.includes(suggestion) ? suggestion : null
  const preset = !source
    ? saved
    : saved && available.includes(saved)
      ? saved
      : (recommended ?? available[0] ?? null)
  const blocked = !!source && !available.length && !loading
  const repeated = blocked && !!request?.retry
  function qualityHint() {
    if (loading) return 'Preparing screen sharing…'
    if (repeated) return 'Screen sharing is unavailable right now.'
    if (blocked) return 'Couldn’t prepare screen sharing.'
    if (previous && !portal) return summary
    if (!source) return 'Choose a source to see the recommended quality.'
    if (available.length === 1 && preset)
      return api.caption(preset) + ' is the only available quality.'
    if (saved && saved !== preset)
      return 'Your saved quality is unavailable. Choose another quality.'
    if (preset && preset === recommended) {
      return preset.endsWith('60')
        ? 'Recommended for smooth motion on your connection.'
        : 'Recommended for this source and connection.'
    }
    return recommended
      ? 'Recommended on this connection · ' + api.caption(recommended)
      : 'Select an available quality.'
  }
  function changeTab(next: Tab) {
    if (loading || next === tab) return
    select('')
    setError('')
    setTab(next)
  }
  function refresh(retry?: string) {
    setLoading(true)
    setPermission(false)
    setError('')
    if (!retry) {
      select('')
      setItems([])
    }
    setRequest({ retry })
  }
  async function share() {
    if (!allowed || !source || !preset || busy || loading) return
    setBusy(true)
    setError('')
    try {
      if (previous) {
        const next = await api.privacy(previous.id, false, {
          source: source.id,
          preset,
          cursor: options.cursor,
          sound,
        })
        if (next.state !== 'sharing' || !replaceShare(previous.id, next)) {
          close()
          return
        }
      } else
        await startSharing(
          server,
          channel,
          source.id,
          preset,
          options.cursor,
          sound && source.sound,
        )
    } catch (e) {
      if (previous) {
        if (!cancelling.current) failed?.(name ?? 'The source')
        close()
        return
      }
      setError(api.message(e))
      setBusy(false)
      return
    }
    api.remember(server, preset, options.cursor)
    close()
  }
  const reload = (
    <button className="button secondary" disabled={loading || busy} onClick={() => refresh()}>
      Refresh
    </button>
  )
  return (
    <dialog
      ref={dialog}
      className="stream-picker"
      data-change={previous ? true : undefined}
      aria-labelledby="stream-title"
      onCancel={(e) => {
        e.preventDefault()
        cancel()
      }}
    >
      <header>
        <h2 id="stream-title">{previous ? 'Change source' : 'Choose what to share'}</h2>
        {previous && <small>{previous.source.split(' · ')[0]} paused</small>}
        <button
          type="button"
          aria-label="Close screen picker"
          onClick={cancel}
          disabled={busy && !previous}
        >
          <X size={16} />
        </button>
      </header>
      <p>
        {previous
          ? previous.source.split(' · ')[0] + ' is paused. Only you can see these previews.'
          : 'Sharing sound won’t change your microphone settings.'}
      </p>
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
            {loading && !retrying ? (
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
                disabled={busy || loading || !allowed}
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
                        Select {previous ? 'Resume' : 'Share'} to choose and approve a screen or
                        window in the system dialog.
                      </span>
                    </span>
                  </label>
                ) : (
                  <Thumbnails key={tab} items={choices} selected={selected} select={select} />
                )}
              </fieldset>
            )}
          </div>
        </>
      )}
      {error && <p role="alert">{error}</p>}
      {!allowed && <p role="alert">Sharing is unavailable. Join voice with STREAM permission.</p>}
      {!portal && !permission && choices.length > 0 && (
        <SoundChoice
          switching={(!!previous && !source) || (!!previous && soundAvailable)}
          available={soundAvailable}
          enabled={sound}
          busy={busy || loading}
          toggle={setSound}
          windowName={tab === 'window' ? (source?.label ?? null) : undefined}
        />
      )}
      <footer ref={footer}>
        <div className="quality-feedback">
          <span
            className="quality-hint"
            data-audible={(previous && sound && !loading && !blocked) || undefined}
            data-error={blocked || undefined}
            aria-live="polite"
          >
            {qualityHint()}
          </span>
          {blocked && (
            <button className="button secondary" onClick={() => refresh(selected)}>
              Try again
            </button>
          )}
          {repeated && (
            <button className="button secondary" onClick={openDiagnostics}>
              Get help
            </button>
          )}
        </div>
        <div className="quality-field">
          Quality
          <ShareQuality
            quality={source?.quality}
            value={preset}
            preparing={loading}
            disabled={busy || loading}
            choose={(next) => setOptions({ ...options, preset: next })}
          />
        </div>
        <label>
          <input
            type="checkbox"
            checked={options.cursor}
            onChange={(e) => setOptions({ ...options, cursor: e.target.checked })}
            disabled={busy}
          />
          Show cursor
        </label>
        <button className="button secondary" onClick={cancel} disabled={busy && !previous}>
          Cancel
        </button>
        <button
          className="button primary"
          disabled={!allowed || !source || !preset || busy || loading}
          onClick={() => void share()}
        >
          {busy ? 'Starting…' : previous ? 'Resume' : 'Share'}
        </button>
      </footer>
    </dialog>
  )
}
