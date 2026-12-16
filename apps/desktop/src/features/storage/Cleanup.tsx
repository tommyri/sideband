import { ChevronDown } from 'lucide-react'
import { useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { errorText } from '../../lib/errors'
import {
  applyUploads,
  formatBytes,
  isConflict,
  reviewUploads,
  uploadBreakdown,
  type Change,
  type Rule,
  type Sort,
  type StorageProps,
  type Usage,
} from './api'
import { useUploadPages } from './useUploadPages'

export type Proposal = { rule: Rule; description: string }
type Outcome =
  | { kind: 'none' }
  | { kind: 'stale'; proposal: Proposal }
  | { kind: 'done'; usage: Usage; detail: string }
type Props = StorageProps & {
  byRule: boolean
  sort: Sort
  channelName: (id: string, name: string) => string
  selected: Proposal | null
  selectedCount: number
  editRule: (open: boolean) => void
  reset: () => void
  children: ReactNode
}

const labels = {
  largerThan: 'Larger than',
  olderThan: 'Older than',
  channel: 'Channel',
  member: 'Member',
}
type Draft = { kind: keyof typeof labels; value: string; serverWide: boolean }
function newDraft(kind: Draft['kind']): Draft {
  const month = new Date().toISOString().slice(0, 7)
  return {
    kind,
    value: kind === 'largerThan' ? '18' : kind === 'olderThan' ? `${month}-01` : '',
    serverWide: false,
  }
}

export function Cleanup(props: Props) {
  const { byRule, editRule, selected, selectedCount, serverId, setNotice, refresh, reset } = props
  const content = useRef<HTMLDivElement>(null)
  const resultAction = useRef<HTMLButtonElement>(null)
  const reviewAction = useRef<HTMLButtonElement>(null)
  const nextFocus = useRef<'start' | 'review' | null>(null)
  const formId = useId()
  const [draft, setDraft] = useState(() => newDraft('largerThan'))
  const [busy, setBusy] = useState(false)
  const [outcome, setOutcome] = useState<Outcome | null>(null)

  // Review actions are disabled while awaiting the dialog. Restore focus
  // after it closes and the destination controls can accept it again.
  useLayoutEffect(() => {
    if (busy || !content.current || content.current.closest('[hidden]')) return
    if (outcome) resultAction.current?.focus()
    else if (nextFocus.current === 'review' && !reviewAction.current?.disabled)
      reviewAction.current?.focus()
    else if (nextFocus.current)
      content.current.querySelector<HTMLButtonElement>('[aria-pressed=true]')?.focus()
    nextFocus.current = null
  }, [busy, outcome, byRule])

  function switchEditor(open: boolean) {
    nextFocus.current = 'start'
    editRule(open)
    setOutcome(null)
  }

  async function review(proposal: Proposal) {
    if (busy) return
    nextFocus.current = 'review'
    const { rule, description } = proposal
    const change: Change = { kind: 'cleanup', rule }
    setBusy(true)
    setNotice('')
    let confirmed = false
    try {
      const preview = await reviewUploads(serverId, change)
      if (!content.current || content.current.closest('[hidden]')) return
      const count = preview.usage.files
      if (!count) {
        setOutcome({ kind: 'none' })
        return
      }
      confirmed = await props.confirmReview({
        title: `Remove ${count} ${count === 1 ? 'file' : 'files'}?`,
        description,
        usage: preview.usage,
      })
      if (!content.current) return
      if (!confirmed) {
        if (outcome?.kind === 'stale') setOutcome(null)
        return
      }
      const { usage } = await applyUploads(serverId, change, preview.token)
      reset()
      if (rule.kind === 'selection' && usage.files === 1 && props.sort === 'largest') {
        props.selectTab('overview')
        setNotice(`1 file removed. Estimated space freed · ${formatBytes(usage.reclaimableBytes)}`)
      } else {
        setOutcome({ kind: 'done', usage, detail: byRule ? description : '' })
      }
      // A read failure after commit must never offer to apply the change again.
      await refresh().catch((e) => setNotice(errorText(e)))
    } catch (error) {
      if (!content.current || content.current.closest('[hidden]')) return
      if (!isConflict(error)) setNotice(errorText(error))
      else if (!confirmed && rule.kind === 'selection') {
        // The server won't identify a missing or newly hidden file. Reload
        // eligible rows and let the administrator choose again.
        reset()
        setOutcome(null)
        setNotice('The matching files have changed. Select files again.')
        await refresh().catch((e) => setNotice(errorText(e)))
      } else setOutcome({ kind: 'stale', proposal })
    } finally {
      setBusy(false)
    }
  }

  if (outcome) {
    const done = outcome.kind === 'done'
    const one = done && outcome.usage.files === 1
    return (
      <>
        <div ref={content} className="storage-content inventory-outcome" role="status">
          {done ? (
            <>
              <h3>
                {outcome.usage.files} {one ? 'file' : 'files'} removed
              </h3>
              {outcome.detail && <strong>{outcome.detail}</strong>}
              <p>
                Estimated space freed · {formatBytes(outcome.usage.reclaimableBytes)}. The{' '}
                {one ? 'message and filename are' : 'messages and filenames are'} still available.
              </p>
              {outcome.detail && <p>You can find this cleanup in the audit log.</p>}
            </>
          ) : outcome.kind === 'stale' ? (
            <>
              <h3>The matching files have changed</h3>
              <p>No files were removed. Review the latest count and space before continuing.</p>
            </>
          ) : (
            <>
              <h3>No files match this rule</h3>
              <p>Try another size or date. No files were removed.</p>
            </>
          )}
        </div>
        <footer className="storage-footer inventory-result">
          {done ? (
            <button ref={resultAction} className="storage-button primary" onClick={props.close}>
              Done
            </button>
          ) : outcome.kind === 'stale' ? (
            <>
              <button
                ref={resultAction}
                className="storage-button"
                disabled={busy}
                onClick={() => switchEditor(false)}
              >
                Cancel
              </button>
              <button
                className="storage-button primary"
                disabled={busy}
                onClick={() => review(outcome.proposal)}
              >
                Review again
              </button>
            </>
          ) : (
            <button
              ref={resultAction}
              className="storage-button primary"
              onClick={() => switchEditor(true)}
            >
              Edit rule
            </button>
          )}
        </footer>
      </>
    )
  }

  return (
    <>
      <div
        ref={content}
        inert={busy}
        className={`storage-content ${byRule ? 'inventory-rule' : 'inventory-browser'}`}
      >
        {byRule ? (
          <>
            <h3>Clean up by rule</h3>
            <div className="inventory-choices">
              {(Object.keys(labels) as Draft['kind'][]).map((kind) => (
                <button
                  key={kind}
                  className="storage-choice"
                  disabled={
                    busy ||
                    ((kind === 'channel' || kind === 'member') &&
                      props.overview.usage.files === props.overview.usage.privateFiles)
                  }
                  aria-pressed={draft.kind === kind}
                  onClick={() => {
                    if (draft.kind !== kind) setDraft(newDraft(kind))
                  }}
                >
                  {labels[kind]}
                </button>
              ))}
            </div>
            <RuleFields
              key={draft.kind}
              id={formId}
              serverId={serverId}
              channelName={props.channelName}
              draft={draft}
              edit={setDraft}
              busy={busy}
              review={review}
            />
          </>
        ) : (
          props.children
        )}
      </div>
      <footer className="storage-footer">
        {byRule ? (
          <>
            <span className="inventory-start">Review the impact before removing any files.</span>
            <button
              className="storage-button inventory-cancel"
              disabled={busy}
              onClick={() => switchEditor(false)}
            >
              Cancel
            </button>
            <button
              ref={reviewAction}
              className="storage-button primary inventory-review"
              form={formId}
              type="submit"
              disabled={busy}
            >
              Review removal
            </button>
          </>
        ) : (
          <>
            <button
              className="storage-button inventory-clean inventory-start"
              disabled={busy || !props.overview.usage.files}
              onClick={() => {
                setDraft(newDraft('largerThan'))
                switchEditor(true)
              }}
            >
              Clean up by rule
            </button>
            {!!selectedCount && (
              <span className="inventory-selected">{selectedCount} selected</span>
            )}
            <button
              ref={reviewAction}
              className="storage-button primary inventory-review"
              disabled={busy || !selected}
              onClick={() => selected && review(selected)}
            >
              Review removal
            </button>
          </>
        )}
      </footer>
    </>
  )
}

function RuleFields({
  id,
  serverId,
  channelName,
  draft,
  edit,
  busy,
  review,
}: Pick<Props, 'serverId' | 'channelName'> & {
  id: string
  draft: Draft
  edit: (draft: Draft) => void
  busy: boolean
  review: (proposal: Proposal) => void
}) {
  const { kind, value, serverWide } = draft
  const group = kind === 'member' || kind === 'channel' ? kind : null
  const { rows, error } = useUploadPages(uploadBreakdown, serverId, group, true)
  const option = (row: (typeof rows)[number]) =>
    kind === 'channel' ? channelName(row.id, row.name) : row.name
  const update = (next: string) => edit({ kind, value: next, serverWide: false })

  function submit() {
    const scope = serverWide ? ' across the server' : ''
    if (kind === 'largerThan') {
      const bytes = Math.floor(Number(value) * 1024 ** 2)
      if (!value || bytes < 0 || !Number.isSafeInteger(bytes)) return
      review({
        rule: { kind, bytes, serverWide },
        description: `Files larger than ${Number(value)} MiB${scope}`,
      })
    } else if (kind === 'olderThan') {
      const beforeMs = Date.parse(value)
      if (!(beforeMs > 0)) return
      const date = new Date(beforeMs).toLocaleDateString('en-GB', {
        dateStyle: 'long',
        timeZone: 'UTC',
      })
      review({
        rule: { kind, beforeMs, serverWide },
        description: `Files uploaded before ${date}${scope}`,
      })
    } else {
      const row = value ? rows.find((item) => item.id === value) : rows[0]
      if (!row) return
      if (kind === 'channel')
        review({ rule: { kind, channelId: row.id }, description: `All files in ${option(row)}` })
      else
        review({
          rule: { kind, memberId: row.id },
          description: `Files uploaded by ${row.name} in channels you can view`,
        })
    }
  }
  return (
    <form
      id={id}
      onSubmit={(e) => {
        e.preventDefault()
        submit()
      }}
    >
      <div className="inventory-field">
        {kind === 'largerThan' ? (
          <>
            <input
              type="number"
              aria-label="Larger than in MiB"
              required
              min="0"
              step="any"
              max={Math.floor(Number.MAX_SAFE_INTEGER / 1024 ** 2)}
              disabled={busy}
              value={value}
              onChange={(e) => update(e.target.value)}
            />
            <strong>MiB</strong>
          </>
        ) : kind === 'olderThan' ? (
          <input
            type="date"
            aria-label="Older than"
            required
            min="1970-01-02"
            disabled={busy}
            value={value}
            onChange={(e) => update(e.target.value)}
          />
        ) : (
          <div className="inventory-select">
            <select
              aria-label={labels[kind]}
              required
              disabled={busy}
              value={value || rows[0]?.id || ''}
              onChange={(e) => update(e.target.value)}
            >
              {rows.map((row) => (
                <option key={row.id} value={row.id}>
                  {option(row)}
                </option>
              ))}
            </select>
            <ChevronDown size={18} aria-hidden />
          </div>
        )}
      </div>
      {error && <p role="alert">{error}</p>}
      {group ? (
        <p>Only files in channels you can view are eligible. Private uploads are excluded.</p>
      ) : (
        <label className="inventory-scope">
          <input
            className="inventory-check"
            type="checkbox"
            checked={serverWide}
            disabled={busy}
            onChange={(e) => edit({ ...draft, serverWide: e.target.checked })}
          />
          <span>
            <strong>Include private uploads across the server</strong>
            <span>
              This also removes matching files in DMs and channels you can’t view. Only the combined
              count and size will appear in the review.
            </span>
          </span>
        </label>
      )}
    </form>
  )
}
