import { useLayoutEffect, useRef, useState } from 'react'
import { ChevronLeft } from 'lucide-react'
import { errorText } from '../../../lib/errors'
import { setEmojiLimits, type EmojiLimitsView } from '../../emoji/api'
import type { SetEmojiLimitsInput } from '../../../lib/generated/SetEmojiLimitsInput'
import { fieldError, fieldRange, fieldValue, limitFields, parseWhole, type LimitKey } from './model'

type Drafts = Partial<Record<LimitKey, string>>

/**
 * Emoji limits, below the Emoji page. A field shows the limit in force until
 * it is edited; only edited fields that differ are sent.
 */
export function EmojiLimits({
  serverId,
  server,
  limits,
  ceilings,
  back,
}: {
  serverId: string
  /** The server's display name. */
  server: string
  limits: EmojiLimitsView
  ceilings: EmojiLimitsView
  back: () => void
}) {
  const heading = useRef<HTMLHeadingElement>(null)
  const inputs = useRef<Partial<Record<LimitKey, HTMLInputElement | null>>>({})
  const [drafts, setDrafts] = useState<Drafts>({})
  const [checked, setChecked] = useState<Partial<Record<LimitKey, boolean>>>({})
  const [busy, setBusy] = useState(false)
  const [outcome, setOutcome] = useState<{ saved: true } | { error: string } | null>(null)
  useLayoutEffect(() => heading.current?.focus(), [])
  const errorFor = (key: LimitKey) => {
    const field = limitFields.find((f) => f.key === key)!
    const text = drafts[key]
    return text === undefined ? '' : fieldError(field, text, ceilings)
  }
  async function save() {
    if (busy) return
    const invalid = limitFields.filter(({ key }) => errorFor(key))
    if (invalid.length) {
      setChecked(Object.fromEntries(limitFields.map(({ key }) => [key, true])))
      inputs.current[invalid[0]!.key]?.focus()
      return
    }
    const input: SetEmojiLimitsInput = { serverId }
    for (const field of limitFields) {
      const text = drafts[field.key]
      if (text === undefined) continue
      const value = parseWhole(text)! * field.scale
      if (value !== limits[field.key]) input[field.key] = value
    }
    setOutcome(null)
    if (Object.keys(input).length === 1) {
      setOutcome({ saved: true })
      return
    }
    setBusy(true)
    try {
      await setEmojiLimits(input)
      setOutcome({ saved: true })
    } catch (error) {
      setOutcome({ error: errorText(error) })
    } finally {
      setBusy(false)
    }
  }
  return (
    <div className="emoji-admin">
      <button type="button" className="emoji-admin-back" aria-label="Back to Emoji" onClick={back}>
        <ChevronLeft size={16} aria-hidden="true" />
        Emoji
      </button>
      <h2 ref={heading} className="settings-page-title" tabIndex={-1}>
        Emoji limits
      </h2>
      <p className="emoji-admin-description">
        Apply to new emoji. Lowering a limit keeps the emoji {server} already has. The server
        operator sets each maximum.
      </p>
      <form
        className="emoji-limits"
        noValidate
        onSubmit={(event) => {
          event.preventDefault()
          void save()
        }}
      >
        <div className="emoji-limit-grid">
          {limitFields.map((field) => {
            const id = `emoji-limit-${field.key}`
            const error = checked[field.key] ? errorFor(field.key) : ''
            const label = typeof field.label === 'string' ? field.label : field.label(server)
            return (
              <div className="emoji-limit" key={field.key}>
                <label htmlFor={id}>{label}</label>
                <div className="emoji-limit-input">
                  <input
                    id={id}
                    ref={(element) => {
                      inputs.current[field.key] = element
                    }}
                    inputMode="numeric"
                    autoComplete="off"
                    value={drafts[field.key] ?? fieldValue(field, limits)}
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
                <p id={`${id}-help`} className={error ? 'emoji-limit-error' : undefined}>
                  {error || fieldRange(field, ceilings)}
                </p>
              </div>
            )
          })}
        </div>
        <div className="emoji-limits-actions">
          <button className="button primary" aria-disabled={busy}>
            Save limits
          </button>
          {outcome && 'error' in outcome ? (
            <p role="alert" className="emoji-limit-error">
              {outcome.error}
            </p>
          ) : (
            <p role="status">
              {outcome
                ? 'Emoji limits saved.'
                : 'Changes apply to the next upload and are recorded in the audit log.'}
            </p>
          )}
        </div>
      </form>
    </div>
  )
}
