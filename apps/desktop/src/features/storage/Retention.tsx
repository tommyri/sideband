import { useAdminEdits } from '../settings/adminSection'
import { ChevronDown } from 'lucide-react'
import { useId, useRef, useState } from 'react'
import { errorText } from '../../lib/errors'
import {
  applyUploads,
  formatPeriod,
  isConflict,
  reviewUploads,
  type Change,
  type StorageProps,
  type Unit,
} from './api'
import './retention.css'

type Draft = { revision: string; forever: boolean; amount: string; unit: Unit }
const maxPeriodValue = 0xffffffff // Period.value is a u32 on the wire.

export function Retention({ serverId, overview, refresh, setNotice, confirmReview }: StorageProps) {
  const { policy } = overview
  const content = useRef<HTMLDivElement>(null)
  const feedbackId = useId()
  const [busy, setBusy] = useState(false)
  // A clean tab follows live updates. Keep the original revision with local
  // edits so a background refresh can never authorize a stale save.
  const [draft, setDraft] = useState<Draft | null>(null)
  useAdminEdits(!!draft, busy)
  const fields: Draft = draft ?? {
    revision: policy.revision,
    forever: !policy.period,
    amount: String(policy.period?.value ?? 7),
    unit: policy.period?.unit ?? 'days',
  }
  const { forever, amount, unit, revision } = fields
  const value = Number(amount)
  const invalid = !forever && (!/^\d+$/.test(amount) || value < 1 || value > maxPeriodValue)
  const stale = !busy && revision !== policy.revision
  const prompt = forever && policy.needsChoice

  function edit(patch: Partial<Omit<Draft, 'revision'>>) {
    const next = { ...fields, ...patch }
    const matches = next.forever
      ? !policy.period
      : next.unit === policy.period?.unit && next.amount === String(policy.period.value)
    setDraft(matches && !stale ? null : next)
    setNotice('')
  }

  function reset() {
    setDraft(null)
    setNotice('')
  }

  async function save() {
    const period = forever ? null : { value, unit }
    const change: Change = { kind: 'retention', period, revision }
    setBusy(true)
    setNotice('')
    try {
      const review = await reviewUploads(serverId, change)
      if (!content.current || content.current.closest('[hidden]')) return
      if (period) {
        const next = formatPeriod(period)
        const confirmed = await confirmReview({
          title: `Keep files for ${next}?`,
          description: `${formatPeriod(policy.period)} → ${next} · All conversations`,
          usage: review.usage,
          retention: true,
        })
        if (!confirmed || !content.current) return
      }
      await applyUploads(serverId, change, review.token)
      setNotice('Changes saved')
      await refresh().catch((error) => setNotice(errorText(error)))
      setDraft(null)
    } catch (error) {
      if (!isConflict(error)) return setNotice(errorText(error))
      // A match can change during review even if the period did not.
      setDraft(fields)
      const latest = await refresh().catch((readError) => setNotice(errorText(readError)))
      if (latest && latest.policy.revision === revision)
        setNotice('Uploads changed. Review changes again.')
    } finally {
      setBusy(false)
    }
  }

  return (
    <>
      <div className="storage-content retention-content" ref={content}>
        <h3>How long to keep uploads</h3>
        <p>One period applies to files in channels, voice rooms and direct messages.</p>
        <div className="retention-choices">
          <button
            className="storage-choice"
            aria-pressed={!forever}
            disabled={busy}
            onClick={() => edit({ forever: false })}
          >
            Set a period
          </button>
          <button
            className="storage-choice"
            aria-pressed={forever}
            disabled={busy}
            onClick={() => edit({ forever: true })}
          >
            Forever
          </button>
        </div>
        {forever ? (
          <p className="retention-forever">
            Files stay available until someone removes them or deletes the message.
          </p>
        ) : (
          <div className="retention-period">
            <input
              aria-label="Retention amount"
              aria-invalid={invalid}
              aria-describedby={invalid && !stale ? feedbackId : undefined}
              inputMode="numeric"
              value={amount}
              disabled={busy}
              onChange={(event) => edit({ amount: event.target.value })}
            />
            <div className="retention-unit">
              <select
                aria-label="Time unit"
                value={unit}
                disabled={busy}
                onChange={(event) => edit({ unit: event.target.value as Unit })}
              >
                <option value="days">Days</option>
                <option value="weeks">Weeks</option>
                <option value="months">Months</option>
                <option value="years">Years</option>
              </select>
              <ChevronDown size={18} aria-hidden />
            </div>
            {!invalid && <p>Measured from the upload date.</p>}
          </div>
        )}
        {stale || invalid ? (
          <div className="retention-note" role="alert" id={feedbackId}>
            <strong>{stale ? 'Retention changed' : 'Enter a positive number'}</strong>
            <p>
              {stale
                ? `${overview.change?.actorName || 'Another administrator'} changed retention to ${formatPeriod(policy.period)}. Your draft is still here. Load changes before saving.`
                : 'Use a whole number greater than zero or choose Forever.'}
            </p>
          </div>
        ) : prompt ? (
          <div className="retention-note" role="status">
            <strong>Choose a period for this server</strong>
            <p>
              This server was upgraded. All uploads are kept until you choose a period. Select Keep
              forever to confirm the current setting.
            </p>
          </div>
        ) : (
          <div className="retention-explanation">
            <strong>When a file expires, the message and filename stay visible.</strong>
            <p>
              This leaves profile pictures, server artwork, custom emoji and link previews
              unchanged.
            </p>
          </div>
        )}
      </div>
      <footer className="storage-footer retention-footer">
        {draft && (
          <button className="storage-button" disabled={busy} onClick={reset}>
            Cancel
          </button>
        )}
        {/* Keep the review opener focusable while its modal is active. */}
        <button
          className="storage-button primary"
          disabled={!stale && (invalid || (!draft && !prompt))}
          aria-disabled={busy || undefined}
          onClick={busy ? undefined : stale ? reset : save}
        >
          {stale
            ? 'Load changes'
            : prompt
              ? 'Keep forever'
              : forever || !draft
                ? 'Save retention'
                : 'Review changes'}
        </button>
      </footer>
    </>
  )
}
