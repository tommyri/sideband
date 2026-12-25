import { useAdminEdits } from '../../settings/adminSection'
import { useLayoutEffect, useRef, useState } from 'react'
import { ChevronLeft } from 'lucide-react'
import { errorText } from '../../../lib/errors'
import { setEmojiLimits, type EmojiLimitsView } from '../../emoji/api'
import type { SetEmojiLimitsInput } from '../../../lib/generated/SetEmojiLimitsInput'
import { SettingsConflict } from '../SettingsConflict'
import { compareEmojiLimits } from '../settingsMerge'
import { interrupted, interruption, useOutcome, useWrite } from '../useWrite'
import { requestSettingsLeave } from '../../settings/navigation'
import { SettingsLeaveGuard } from '../../settings/SettingsLeaveGuard'
import { fieldError, fieldRange, fieldValue, limitFields, parseLimit, type LimitKey } from './model'

type Drafts = Partial<Record<LimitKey, string>>
type Sent = { drafts: Drafts; input: SetEmojiLimitsInput }

/**
 * Emoji limits, below the Emoji page. A field shows the limit in force until
 * it is edited; only edited fields that differ are sent, and a saved field
 * follows the server again. Leaving with unsaved edits asks first.
 */
export function EmojiLimits({
  serverId,
  server,
  limits,
  ceilings,
  revision,
  connected = true,
  waiting = false,
  recheck,
  back,
}: {
  serverId: string
  /** The server's display name. */
  server: string
  limits: EmojiLimitsView
  ceilings: EmojiLimitsView
  /** Changes with every read of the set and every event applied to it. */
  revision: number
  connected?: boolean
  waiting?: boolean
  recheck?: () => void
  back: () => void
}) {
  const heading = useRef<HTMLHeadingElement>(null)
  const inputs = useRef<Partial<Record<LimitKey, HTMLInputElement | null>>>({})
  const [drafts, setDrafts] = useState<Drafts>({})
  // What each limit was when its edit began. A limit that someone else changed
  // since must not be overwritten without a review.
  const [opening, setOpening] = useState(limits)
  const [checked, setChecked] = useState<Partial<Record<LimitKey, boolean>>>({})
  const { send, saving: busy, lost, settle: forget } = useWrite<Sent>(connected)
  const [outcome, setOutcome] = useState<{ saved: true } | { error: string } | null>(null)
  // The reply to a save, shown until the set's own update arrives: the next
  // read of the set or event applied to it changes `revision`.
  const [applied, setApplied] = useState<{ after: number; saved: EmojiLimitsView }>()
  const shown = applied?.after === revision ? applied.saved : limits
  useLayoutEffect(() => heading.current?.focus(), [])
  const fieldOf = (key: LimitKey) => limitFields.find((f) => f.key === key)!
  const errorFor = (key: LimitKey) => {
    const text = drafts[key]
    return text === undefined ? '' : fieldError(fieldOf(key), text, ceilings)
  }
  const edited = limitFields.filter(
    (field) => drafts[field.key] !== undefined && drafts[field.key] !== fieldValue(field, shown),
  )
  const paused = !connected || waiting || !!lost
  // Our own save can be in the set before its answer arrives.
  const conflict = !busy && !lost && edited.some(({ key }) => shown[key] !== opening[key])
  useAdminEdits({ dirty: edited.length > 0, busy, waiting: paused, told: conflict || !!outcome })
  /** Forget the edits that were sent (or matched), so those fields follow the server. */
  const settle = (sent: Drafts, saved: EmojiLimitsView) => {
    const keys = Object.keys(sent) as LimitKey[]
    setOpening((old) => ({ ...old, ...Object.fromEntries(keys.map((key) => [key, saved[key]])) }))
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
  useOutcome(lost, connected && !waiting, ({ drafts, input }) => {
    forget()
    if (limitFields.every(({ key }) => input[key] === undefined || input[key] === limits[key])) {
      settle(drafts, limits)
      setOutcome({ saved: true })
    } else setOutcome({ error: interrupted.failed })
  })
  async function save() {
    if (busy || paused || conflict) return
    const invalid = limitFields.filter(({ key }) => errorFor(key))
    if (invalid.length) {
      setChecked(Object.fromEntries(limitFields.map(({ key }) => [key, true])))
      inputs.current[invalid[0]!.key]?.focus()
      return
    }
    const sent: Drafts = { ...drafts }
    const input: SetEmojiLimitsInput = { serverId }
    for (const field of limitFields) {
      const text = drafts[field.key]
      if (text === undefined) continue
      const value = parseLimit(field, text)!
      if (value !== shown[field.key]) input[field.key] = value
    }
    setOutcome(null)
    if (Object.keys(input).length === 1) {
      // Nothing differs from the limits in force: nothing to save or report.
      settle(sent, shown)
      return
    }
    try {
      const reply = await send({ drafts: sent, input }, () => setEmojiLimits(input))
      if (!reply) {
        recheck?.()
        return
      }
      setApplied({ after: revision, saved: reply.answer })
      settle(sent, reply.answer)
      setOutcome({ saved: true })
    } catch (error) {
      setOutcome({ error: errorText(error) })
    }
  }
  return (
    <div className="emoji-admin">
      <button
        type="button"
        className="emoji-admin-back"
        aria-label="Back to Emoji"
        onClick={() => requestSettingsLeave(back)}
      >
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
                    readOnly={paused}
                    value={drafts[field.key] ?? fieldValue(field, shown)}
                    aria-invalid={error ? true : undefined}
                    aria-describedby={`${id}-unit ${id}-help`}
                    onChange={(event) => {
                      const value = event.target.value
                      if (!edited.includes(field))
                        setOpening((old) => ({ ...old, [field.key]: shown[field.key] }))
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
        {conflict && (
          <SettingsConflict<LimitKey, Drafts>
            resource="emoji limits"
            fieldLabel={(key) => {
              const { label } = fieldOf(key)
              return typeof label === 'string' ? label : label(server)
            }}
            paused={paused}
            compare={(choices) => compareEmojiLimits(opening, drafts, shown, choices)}
            apply={(chosen) => {
              setOpening(shown)
              setDrafts(chosen)
              setChecked({})
              setOutcome(null)
              inputs.current[limitFields[0].key]?.focus({ preventScroll: true })
            }}
          />
        )}
        <div className="emoji-limits-actions">
          <button className="button primary" aria-disabled={busy} disabled={paused || conflict}>
            Save limits
          </button>
          {lost ? (
            <p role="alert" className="emoji-limit-error">
              {interruption(connected)}
            </p>
          ) : outcome && 'error' in outcome ? (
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
      {edited.length > 0 && (
        <SettingsLeaveGuard
          kind="emojiLimits"
          locked={busy}
          onReturn={() => inputs.current[edited[0]!.key]?.focus()}
        />
      )}
    </div>
  )
}
