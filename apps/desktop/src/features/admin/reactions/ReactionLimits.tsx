// Reaction limits (#79), the Reactions part of Server settings, as drawn in
// “Reaction limits · Server settings”. A field shows the limit in force until
// it is edited; Save reaction limits reads the limits in force and sends
// only the edited fields that differ from them, and a saved field follows
// the server again. The button is off while nothing is edited (the dialog's
// own Save settings is separate). A value outside the range shows the
// range's message in Alert, and Save reaction limits moves focus to it.
import { useEffect, useRef, useState } from 'react'
import { errorText } from '../../../lib/errors'
import type { ReactionLimitsView } from '../../../lib/generated/ReactionLimitsView'
import type { SetReactionLimitsInput } from '../../../lib/generated/SetReactionLimitsInput'
import { getReactionLimits, setReactionLimits } from '../../reactions/api'
import {
  limitError,
  limitRange,
  parseLimit,
  reactionLimitFields,
  type ReactionLimitKey,
} from './model'
import './reaction-limits.css'

type Drafts = Partial<Record<ReactionLimitKey, string>>

export function ReactionLimits({
  server,
  disabled,
  onDirty,
}: {
  server: string
  /** The surrounding dialog is busy or asking to discard. */
  disabled: boolean
  /** Whether there are unsaved edits, for the dialog's discard question. */
  onDirty: (dirty: boolean) => void
}) {
  const inputs = useRef<Partial<Record<ReactionLimitKey, HTMLInputElement | null>>>({})
  const [view, setView] = useState<ReactionLimitsView | null>(null)
  const [loadError, setLoadError] = useState('')
  const [drafts, setDrafts] = useState<Drafts>({})
  const [checked, setChecked] = useState<Partial<Record<ReactionLimitKey, boolean>>>({})
  const [busy, setBusy] = useState(false)
  const [outcome, setOutcome] = useState<{ saved: true } | { error: string } | null>(null)

  useEffect(() => {
    let active = true
    getReactionLimits(server).then(
      (next) => active && setView(next),
      (error) => active && setLoadError(errorText(error)),
    )
    return () => {
      active = false
    }
  }, [server])

  const edited = view
    ? reactionLimitFields.filter(
        ({ key }) => drafts[key] !== undefined && drafts[key] !== String(view.limits[key]),
      )
    : []
  const dirty = edited.length > 0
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
    if (busy || !view) return
    const invalid = reactionLimitFields.filter(({ key }) => errorFor(key))
    if (invalid.length) {
      setChecked(Object.fromEntries(reactionLimitFields.map(({ key }) => [key, true])))
      inputs.current[invalid[0]!.key]?.focus()
      return
    }
    const sent: Drafts = { ...drafts }
    setOutcome(null)
    setBusy(true)
    try {
      // Compared with the limits in force now, not when the section opened:
      // another admin may have changed one, and typing the old value back
      // must still set it.
      const fresh = await getReactionLimits(server)
      setView(fresh)
      const input: SetReactionLimitsInput = { serverId: server }
      for (const { key } of reactionLimitFields) {
        const text = drafts[key]
        if (text === undefined) continue
        const value = parseLimit(text)!
        if (value !== fresh.limits[key]) input[key] = value
      }
      if (Object.keys(input).length > 1) {
        setView(await setReactionLimits(input))
        setOutcome({ saved: true })
      }
      settle(sent)
    } catch (error) {
      setOutcome({ error: errorText(error) })
      // Show the limits in force after a refusal, when they can be read.
      getReactionLimits(server).then(setView, () => {})
    } finally {
      setBusy(false)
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
          <div className="reaction-limits-actions">
            <button className="button primary" aria-disabled={busy} disabled={!dirty}>
              {busy ? 'Saving…' : 'Save reaction limits'}
            </button>
            {outcome && 'error' in outcome ? (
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
