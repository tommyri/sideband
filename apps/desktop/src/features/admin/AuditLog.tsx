import { AdminSurface } from '../settings/AdminSurface'
import { useTime } from '../display/time'
import { useMemo, useState } from 'react'
import type { ServerView } from '../../lib/generated/ServerView'
import type { AuditEntryView } from '../../lib/generated/AuditEntryView'
import { errorText } from '../chat/api'
import { auditFilters, auditPage, emptyFilters, type AuditFilters } from './audit'
import { useAdminChanges } from './useAdminChanges'
import { usePages } from './usePages'
import './admin.css'

export function AuditLog({
  server,
  view,
  connected,
  close,
}: {
  server: string
  view: ServerView
  connected: boolean
  close: () => void
}) {
  const time = useTime()
  const [invalid, setInvalid] = useState('')
  const [actor, setActor] = useState('')
  const [action, setAction] = useState('')
  const [since, setSince] = useState('')
  const [until, setUntil] = useState('')
  const [filters, setFilters] = useState<AuditFilters>(emptyFilters)
  const permitted = view.canViewAuditLog
  const read = useMemo(
    () =>
      permitted
        ? (before: string | null) => auditPage({ serverId: server, before, ...filters })
        : null,
    [server, permitted, filters],
  )
  const log = usePages<AuditEntryView>({ read, enabled: connected, appendOnly: true })
  const { rows, loading, hasMore } = log
  useAdminChanges(server, log.refreshInBackground)
  const error = invalid || log.error
  const apply = () => {
    try {
      setFilters(auditFilters(actor, action, since, until))
      setInvalid('')
    } catch (e) {
      setInvalid(errorText(e))
    }
  }
  const reset = () => {
    setActor('')
    setAction('')
    setSince('')
    setUntil('')
    setInvalid('')
    setFilters({ ...emptyFilters })
  }
  return (
    <AdminSurface title="Audit log" className="admin-dialog audit-dialog" close={close}>
      <p>Review server activity. Filters match exactly; dates use your local time.</p>
      {!view.canViewAuditLog && (
        <p role="alert">You no longer have permission to view the audit log.</p>
      )}
      <form
        className="audit-filters"
        onSubmit={(event) => {
          event.preventDefault()
          apply()
        }}
      >
        <label>
          Actor ID
          <input
            list="audit-actors"
            value={actor}
            readOnly={!connected}
            onChange={(e) => setActor(e.target.value)}
            placeholder="All actors"
          />
        </label>
        <datalist id="audit-actors">
          {view.members.map((member) => (
            <option key={member.id} value={member.id}>
              {member.displayName || member.username}
            </option>
          ))}
        </datalist>
        <label>
          Action
          <input
            value={action}
            readOnly={!connected}
            onChange={(e) => setAction(e.target.value)}
            placeholder="e.g. invite.create"
            maxLength={128}
          />
        </label>
        <label>
          From (inclusive)
          <input
            type="datetime-local"
            value={since}
            readOnly={!connected}
            onChange={(e) => setSince(e.target.value)}
          />
        </label>
        <label>
          Before (exclusive)
          <input
            type="datetime-local"
            value={until}
            readOnly={!connected}
            onChange={(e) => setUntil(e.target.value)}
          />
        </label>
        <div className="audit-tools">
          <button className="button primary" disabled={!permitted || !connected}>
            Apply filters
          </button>
          <button
            type="button"
            className="button secondary"
            disabled={!permitted || !connected}
            onClick={reset}
          >
            Reset filters
          </button>
          <button
            type="button"
            className="button secondary"
            disabled={!permitted || !connected || loading}
            onClick={() => {
              setInvalid('')
              void log.refresh()
            }}
          >
            Refresh
          </button>
        </div>
      </form>
      {error && <p role="alert">{error}</p>}
      {permitted && (
        <>
          <div className="invite-table-wrap" aria-busy={loading}>
            <table>
              <thead>
                <tr>
                  <th>Time</th>
                  <th>Actor</th>
                  <th>Action / target</th>
                  <th>Details</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((row) => {
                  const member = view.members.find((m) => m.id === row.actorId)
                  return (
                    <tr key={row.id}>
                      <td>
                        <time dateTime={new Date(row.createdAt).toISOString()}>
                          {time.dateTime.format(row.createdAt)}
                        </time>
                      </td>
                      <td>
                        {row.actorId === null
                          ? 'System'
                          : member?.displayName || member?.username || 'Unknown member'}
                        {row.actorId && <small>{row.actorId}</small>}
                      </td>
                      <td>
                        {row.action}
                        <small>
                          {row.targetKind}
                          {row.targetId ? ` · ${row.targetId}` : ''}
                        </small>
                      </td>
                      <td>
                        <details>
                          <summary>Inspect event</summary>
                          <small>Event ID: {row.id}</small>
                          <pre>{row.details}</pre>
                        </details>
                      </td>
                    </tr>
                  )
                })}
              </tbody>
            </table>
          </div>
          {loading ? (
            <p role="status">Loading audit log…</p>
          ) : rows.length === 0 && !error && connected ? (
            <p role="status">No events match these filters.</p>
          ) : null}
          {hasMore && (
            <button
              className="button secondary"
              disabled={loading || !connected}
              onClick={() => void log.older()}
            >
              Load older events
            </button>
          )}
        </>
      )}
    </AdminSurface>
  )
}
