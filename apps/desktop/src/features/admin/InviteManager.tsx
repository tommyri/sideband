import { AdminSurface } from '../settings/AdminSurface'
import { useTime } from '../display/time'
import { AudioLines, ChevronRight, X } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import type { InviteView } from '../../lib/generated/InviteView'
import type { CreatedInvite } from '../../lib/generated/CreatedInvite'
import type { ServerView } from '../../lib/generated/ServerView'
import { errorText } from '../chat/api'
import {
  canRevoke,
  createInvite,
  invitePage,
  inviteStatus,
  parseUses,
  revokeInvite,
} from './invites'
import { InvitationResult } from './InvitationResult'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import { useAdminChanges } from './useAdminChanges'
import { usePages } from './usePages'
import './admin.css'
import { serverName } from '../../lib/serverName'
export function InviteManager({
  server,
  view,
  connected,
  close,
}: {
  server: ServerSummary
  view: ServerView
  connected: boolean
  close: () => void
}) {
  const time = useTime()
  const createButton = useRef<HTMLButtonElement>(null)
  const [busy, setBusy] = useState(false)
  const [failed, setError] = useState('')
  const [notice, setNotice] = useState('')
  const [uses, setUses] = useState('1')
  const [expiry, setExpiry] = useState('24')
  const [created, setCreated] = useState<CreatedInvite | null>(null)
  const [pending, setPending] = useState<InviteView | null>(null)
  const [now, setNow] = useState(Date.now)
  const alive = useRef(true)
  const confirmation = useRef<HTMLButtonElement>(null)
  const read = useCallback((before: string | null) => invitePage(server.id, before), [server.id])
  const list = usePages<InviteView>({ read, enabled: connected })
  const { rows, loading, hasMore } = list
  const error = failed || list.error
  // No event says that an invite was used, but a new member may have used one.
  useAdminChanges(server.id, list.refreshInBackground, {
    kinds: ['invitesChanged'],
    members: view.members,
  })
  useEffect(() => {
    alive.current = true
    const timer = setInterval(() => setNow(Date.now()), 30_000)
    return () => {
      alive.current = false
      clearInterval(timer)
    }
  }, [])
  const create = async () => {
    if (busy || !connected || !view.canCreateInvites) return
    setError('')
    setNotice('')
    let maxUses: number | null
    try {
      maxUses = parseUses(uses)
    } catch (e) {
      setError(errorText(e))
      return
    }
    setBusy(true)
    try {
      const result = await createInvite({
        serverId: server.id,
        maxUses,
        expiresInHours: expiry ? Number(expiry) : null,
      })
      if (!alive.current) return
      setUses('1')
      setExpiry('24')
      setCreated(result)
      await list.refresh()
    } catch (e) {
      if (alive.current)
        setError(
          `${errorText(e)} If the connection was interrupted, refresh the list before creating another invite.`,
        )
    } finally {
      if (alive.current) setBusy(false)
    }
  }
  const revoke = async () => {
    if (
      !pending ||
      busy ||
      !connected ||
      !canRevoke(pending, view.ownUserId, view.canCreateInvites, view.canManageInvites)
    )
      return
    setBusy(true)
    setError('')
    setNotice('')
    try {
      await revokeInvite(server.id, pending.id)
      if (!alive.current) return
      if (created?.id === pending.id) setCreated(null)
      setPending(null)
      setNotice('Invite revoked. It can no longer be used.')
      await list.refresh()
    } catch (e) {
      if (alive.current) setError(errorText(e))
    } finally {
      if (alive.current) setBusy(false)
    }
  }
  return (
    <AdminSurface
      secret={!!created}
      dirty={!created && (uses !== '1' || expiry !== '24')}
      className="admin-dialog invites-dialog"
      title={created || !view.canCreateInvites ? 'Invites' : 'Invite a friend'}
      busy={busy}
      close={close}
      header={
        (created && (
          <header className="invitation-bar">
            <AudioLines aria-hidden size={22} />
            <span>{serverName(server)}</span>
            <ChevronRight aria-hidden size={18} />
            <h2>Invites</h2>
            <button type="button" aria-label="Close" disabled={busy} onClick={close}>
              <X aria-hidden size={20} />
            </button>
          </header>
        )) ||
        undefined
      }
    >
      {created ? (
        <InvitationResult
          server={server}
          invite={created}
          done={() => {
            setCreated(null)
            requestAnimationFrame(() => createButton.current?.focus())
          }}
        />
      ) : (
        <>
          <p className="invite-server">{serverName(server)}</p>
          {!connected && <p role="status">Reconnect to manage invites.</p>}
          <p>
            {view.canManageInvites ? 'All server invites' : 'Your invites'} · Codes are shown once
            when created and cannot be recovered later.
          </p>
          {view.canCreateInvites && (
            <form
              className="invite-create"
              onSubmit={(e) => {
                e.preventDefault()
                void create()
              }}
            >
              <label>
                Maximum uses
                <input
                  inputMode="numeric"
                  value={uses}
                  onChange={(e) => setUses(e.target.value)}
                  placeholder="Unlimited"
                  disabled={busy || !connected}
                />
              </label>
              <label>
                Expires after
                <select
                  value={expiry}
                  onChange={(e) => setExpiry(e.target.value)}
                  disabled={busy || !connected}
                >
                  <option value="1">1 hour</option>
                  <option value="24">1 day</option>
                  <option value="168">7 days</option>
                  <option value="720">30 days</option>
                  <option value="">Never</option>
                </select>
              </label>
              <button
                ref={createButton}
                className="button primary"
                disabled={busy || !connected}
                type="submit"
              >
                Create invite
              </button>
              <small>Leave maximum uses blank for unlimited uses.</small>
            </form>
          )}
          {error && <p role="alert">{error}</p>}
          {notice && <p role="status">{notice}</p>}
          <div className="invite-list-tools">
            <h3>Invite history</h3>
            <button
              className="button secondary"
              disabled={loading || busy || !connected}
              onClick={() => {
                setError('')
                void list.refresh()
              }}
            >
              Refresh
            </button>
          </div>
          {loading && <p role="status">Loading invites…</p>}
          {!loading && rows.length === 0 && <p>No invites to display.</p>}
          <div className="invite-table-wrap" hidden={!rows.length}>
            <table>
              <thead>
                <tr>
                  <th>Invite / creator</th>
                  <th>Uses</th>
                  <th>Expires</th>
                  <th>Status</th>
                  <th>Action</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((invite) => (
                  <tr key={invite.id}>
                    <td>
                      <code title={invite.id}>{invite.id.slice(-8)}</code>
                      <small>
                        {view.members.find((m) => m.id === invite.createdBy)?.username ??
                          invite.createdBy}
                      </small>
                      <small>Created {time.dateTime.format(invite.createdAt)}</small>
                    </td>
                    <td>
                      {invite.uses} / {invite.maxUses ?? '∞'}
                    </td>
                    <td>
                      {invite.expiresAt === null ? 'Never' : time.dateTime.format(invite.expiresAt)}
                    </td>
                    <td>{inviteStatus(invite, now)}</td>
                    <td>
                      <button
                        className="button secondary"
                        disabled={
                          busy ||
                          !connected ||
                          !canRevoke(
                            invite,
                            view.ownUserId,
                            view.canCreateInvites,
                            view.canManageInvites,
                          )
                        }
                        onClick={() => {
                          setPending(invite)
                          requestAnimationFrame(() => confirmation.current?.focus())
                        }}
                      >
                        Revoke
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {hasMore && (
            <button
              className="button secondary"
              disabled={loading || busy || !connected}
              onClick={() => void list.older()}
            >
              Load older invites
            </button>
          )}
          {pending && (
            <section className="invite-confirm" role="alertdialog" aria-labelledby="revoke-title">
              <h3 id="revoke-title">Revoke invite {pending.id.slice(-8)}?</h3>
              <p>
                New members will no longer be able to register with this code. Existing members keep
                their accounts.
              </p>
              <button
                ref={confirmation}
                className="button primary"
                disabled={busy || !connected}
                onClick={() => void revoke()}
              >
                Confirm revoke
              </button>
              <button className="button secondary" disabled={busy} onClick={() => setPending(null)}>
                Cancel
              </button>
            </section>
          )}
        </>
      )}
    </AdminSurface>
  )
}
