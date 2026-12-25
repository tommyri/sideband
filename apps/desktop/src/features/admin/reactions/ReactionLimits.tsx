// Reaction limits save independently of the server profile. Keep the
// revision that the admin edited until a save or an explicit merge.
import { useEffect, useRef, useState } from 'react'
import { errorText } from '../../../lib/errors'
import type { ReactionLimitsView } from '../../../lib/generated/ReactionLimitsView'
import { getReactionLimits, setReactionLimits } from '../../reactions/api'
import { interrupted, interruption, useWrite } from '../useWrite'
import { SettingsConflict } from '../SettingsConflict'
import { compareLimits } from '../settingsMerge'
import { settingsConflict, useSettingsUpdates } from '../useSettingsUpdates'
import {
  limitError,
  parseLimit,
  limitRange,
  limitUpdate,
  reactionLimitFields,
  type Drafts,
  type ReactionLimitKey,
} from './model'
import './reaction-limits.css'

export function ReactionLimits({
  server,
  connected = true,
  disabled,
  onDirty,
  onSaving,
  onReturn,
}: {
  server: string
  connected?: boolean
  /** The surrounding dialog is busy or asking to discard. */
  disabled: boolean
  /** Whether there are unsaved edits, for the dialog's discard question. */
  onDirty: (dirty: boolean) => void
  /** Keep the section mounted until the native write settles. */
  onSaving?: (busy: boolean) => void
  onReturn?: (state: { waiting: boolean; told: boolean }) => void
}) {
  const inputs = useRef<Partial<Record<ReactionLimitKey, HTMLInputElement | null>>>({})
  const mounted = useRef(false)
  const [view, setView] = useState<ReactionLimitsView | null>(null)
  const [loadError, setLoadError] = useState('')
  const [drafts, setDrafts] = useState<Drafts>({})
  const [checked, setChecked] = useState<Partial<Record<ReactionLimitKey, boolean>>>({})
  const { send, saving: busy, lost, settle: forget } = useWrite<Drafts>(connected)
  const [outcome, setOutcome] = useState<{ saved: true } | { error: string } | null>(null)

  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [server])

  const edited = view
    ? reactionLimitFields.filter(
        ({ key }) => drafts[key] !== undefined && drafts[key] !== String(view.limits[key]),
      )
    : []
  const dirty = edited.length > 0
  const { newer, apply, refresh, waiting, recheck } = useSettingsUpdates({
    server,
    kind: 'reactionLimitsChanged',
    read: getReactionLimits,
    enabled: connected,
    busy,
    dirty,
    revision: view?.revision,
    revisionOf: (next) => next.revision,
    loaded: (next) => {
      setLoadError('')
      setView(next)
      setDrafts({})
      setChecked({})
      setOutcome(null)
    },
    failed: (error) => {
      if (view) setOutcome({ error: errorText(error) })
      else setLoadError(errorText(error))
    },
    returned: (next) => {
      setOutcome(null)
      setLoadError('')
      if (!lost || !view) return false
      forget()
      const keys = Object.keys(lost) as ReactionLimitKey[]
      if (keys.every((key) => parseLimit(lost[key]!) === next.limits[key])) {
        apply(next)
        setOutcome({ saved: true })
        return true
      }
      if (next.revision === view.revision) setOutcome({ error: interrupted.failed })
      return false
    },
  })
  const paused = !connected || waiting || !!lost
  const told = !!newer || !!outcome
  useEffect(() => onReturn?.({ waiting: paused, told }), [paused, told, onReturn])
  useEffect(() => onSaving?.(busy), [busy, onSaving])
  useEffect(() => () => onReturn?.({ waiting: false, told: false }), [onReturn])
  useEffect(() => onDirty(dirty), [dirty, onDirty])
  useEffect(() => () => onDirty(false), [onDirty])

  if (loadError)
    return (
      <section className="reaction-limits" aria-labelledby="reaction-limits-title">
        <h3 id="reaction-limits-title">Reactions</h3>
        <p role="alert">{loadError}</p>
      </section>
    )
  if (!view)
    return (
      <section className="reaction-limits" aria-labelledby="reaction-limits-title">
        <h3 id="reaction-limits-title">Reactions</h3>
        <p role="status">Loading reaction limits…</p>
      </section>
    )

  const errorFor = (key: ReactionLimitKey) => {
    const text = drafts[key]
    return text === undefined ? '' : limitError(text, view.ceilings[key])
  }
  /** Forget the edits that were sent (or matched), so those fields follow the server. */
  const settle = (sent: Drafts) => {
    const keys = Object.keys(sent) as ReactionLimitKey[]
    setDrafts((old) => {
      const next = { ...old }
      for (const key of keys) if (next[key] === sent[key]) delete next[key]
      return next
    })
    setChecked((old) => {
      const next = { ...old }
      for (const key of keys) delete next[key]
      return next
    })
  }
  async function save() {
    if (busy || paused || !view || newer || !dirty || disabled) return
    const invalid = reactionLimitFields.filter(({ key }) => errorFor(key))
    if (invalid.length) {
      setChecked(Object.fromEntries(reactionLimitFields.map(({ key }) => [key, true])))
      inputs.current[invalid[0]!.key]?.focus()
      return
    }
    const sent: Drafts = { ...drafts }
    setOutcome(null)
    try {
      const input = limitUpdate(server, view, sent)
      if (input) {
        const saved = await send(sent, () => setReactionLimits(input))
        if (!mounted.current) return
        if (!saved) {
          recheck()
          return
        }
        setView(saved.answer)
        setOutcome({ saved: true })
      }
      settle(sent)
    } catch (error) {
      if (!mounted.current) return
      const conflict = settingsConflict(error)
      setOutcome({
        error: conflict
          ? 'Reaction limits were not saved. Review changes before trying again.'
          : errorText(error),
      })
      if (conflict) refresh()
    }
  }

  return (
    <section className="reaction-limits" aria-labelledby="reaction-limits-title">
      <h3 id="reaction-limits-title">Reactions</h3>
      <p className="reaction-limits-description">
        Limits for each message. Any number of members can add the same emoji. Lowering a limit
        keeps reactions already on messages.
      </p>
      <form
        noValidate
        onSubmit={(event) => {
          event.preventDefault()
          void save()
        }}
      >
        <fieldset disabled={disabled}>
          <div className="reaction-limit-grid">
            {reactionLimitFields.map((field) => {
              const id = `reaction-limit-${field.key}`
              const error = checked[field.key] ? errorFor(field.key) : ''
              return (
                <div className="reaction-limit" key={field.key}>
                  <label htmlFor={id}>{field.label}</label>
                  <div className="reaction-limit-input">
                    <input
                      id={id}
                      ref={(element) => {
                        inputs.current[field.key] = element
                      }}
                      inputMode="numeric"
                      autoComplete="off"
                      readOnly={paused}
                      value={drafts[field.key] ?? String(view.limits[field.key])}
                      aria-invalid={error ? true : undefined}
                      aria-describedby={`${id}-unit ${id}-help`}
                      onChange={(event) => {
                        const value = event.target.value
                        setDrafts((old) => ({ ...old, [field.key]: value }))
                        setOutcome(null)
                      }}
                      onBlur={() =>
                        drafts[field.key] !== undefined &&
                        setChecked((old) => ({ ...old, [field.key]: true }))
                      }
                    />
                    <span id={`${id}-unit`}>{field.unit}</span>
                  </div>
                  <p id={`${id}-help`} className={error ? 'reaction-limit-error' : undefined}>
                    {error || limitRange(view.ceilings[field.key])}
                  </p>
                </div>
              )
            })}
          </div>
          {newer && (
            <SettingsConflict<ReactionLimitKey, { view: ReactionLimitsView; drafts: Drafts }>
              resource="reaction limits"
              change={newer.change}
              paused={paused}
              compare={(choices) => compareLimits(view, drafts, newer, choices)}
              apply={(draft) => {
                apply(draft.view)
                setDrafts(draft.drafts)
                inputs.current.emojiPerMessage?.focus({ preventScroll: true })
              }}
            />
          )}
          <div className="reaction-limits-actions">
            <button
              className="button primary"
              aria-disabled={busy || !!newer}
              disabled={paused || !dirty || !!newer}
            >
              {busy ? 'Saving…' : 'Save reaction limits'}
            </button>
            {lost ? (
              <p role="alert" className="reaction-limit-error">
                {interruption(connected)}
              </p>
            ) : outcome && 'error' in outcome ? (
              <p role="alert" className="reaction-limit-error">
                {outcome.error}
              </p>
            ) : (
              <p role="status">
                {outcome ? 'Reaction limits saved.' : 'The server operator sets each maximum.'}
              </p>
            )}
          </div>
        </fieldset>
      </form>
    </section>
  )
}
