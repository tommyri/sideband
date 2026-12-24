import { AdminSurface } from '../settings/AdminSurface'
import { AdminNotice } from '../settings/AdminNotice'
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
import { interrupted, interruption, useOutcome, useWrite } from './useWrite'
import './admin.css'
import { serverName } from '../../lib/serverName'
/** `newest`: the newest invite known before creating another. */
type Change =
  { kind: 'create'; maxUses: number | null; newest: string } | { kind: 'revoke'; id: string }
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
  const { send, saving: busy, lost, settle } = useWrite<Change>(connected)
  const [failed, setError] = useState('')
  const [notice, setNotice] = useState('')
  const [uses, setUses] = useState('1')
  const [expiry, setExpiry] = useState('24')
  const [created, setCreated] = useState<CreatedInvite | null>(null)
  /** A new invite was removed when the connection dropped. */
  const [hidden, setHidden] = useState(false)
  if (!connected && created) {
    setCreated(null)
    setHidden(true)
    setNotice('')
    setError('')
  }
  const [pending, setPending] = useState<InviteView | null>(null)
  const [now, setNow] = useState(Date.now)
  const alive = useRef(true)
  const confirmation = useRef<HTMLButtonElement>(null)
  const read = useCallback((before: string | null) => invitePage(server.id, before), [server.id])
  const list = usePages<InviteView>({ read, enabled: connected })
  const { rows, loading, hasMore } = list
  const paused = !connected || list.waiting || !!lost
  // Without the first list, a lost answer can't be told from an older invite.
  const starting = loading && !rows.length
  useOutcome(lost, connected && !list.waiting, (change) => {
    settle()
    if (change.kind === 'revoke') {
      const row = rows.find(({ id }) => id === change.id)
      if (row?.revokedAt === null) return setError(interrupted.refused)
      setPending(null)
      if (row) setNotice('Invite revoked. It can no longer be used.')
      return
    }
    const made = rows.some(
      (row) =>
        row.id > change.newest &&
        row.maxUses === change.maxUses &&
        row.createdBy === view.ownUserId,
    )
    if (!made) return setError(interrupted.failed)
    setUses('1')
    setExpiry('24')
    setHidden(true)
  })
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
      setHidden(false)
    }
  }, [])
  const create = async () => {
    if (busy || paused || starting || !view.canCreateInvites) return
    setHidden(false)
    setError('')
    setNotice('')
    let maxUses: number | null
    try {
      maxUses = parseUses(uses)
    } catch (e) {
      setError(errorText(e))
      return
    }
    try {
      const change: Change = { kind: 'create', maxUses, newest: rows[0]?.id ?? '' }
      const reply = await send(change, () =>
        createInvite({
          serverId: server.id,
          maxUses,
          expiresInHours: expiry ? Number(expiry) : null,
        }),
      )
      if (!alive.current) return
      if (!reply) return list.recheck()
      setUses('1')
      setExpiry('24')
      setCreated(reply.answer)
      await list.refresh()
    } catch (e) {
      if (alive.current) setError(errorText(e))
    }
  }
  const revoke = async () => {
    if (
      !pending ||
      busy ||
      paused ||
      !canRevoke(pending, view.ownUserId, view.canCreateInvites, view.canManageInvites)
    )
      return
    setError('')
    setNotice('')
    try {
      const reply = await send({ kind: 'revoke', id: pending.id }, () =>
        revokeInvite(server.id, pending.id),
      )
      if (!alive.current) return
      if (!reply) return list.recheck()
      if (created?.id === pending.id) setCreated(null)
      setPending(null)
      setNotice('Invite revoked. It can no longer be used.')
      await list.refresh()
    } catch (e) {
      if (alive.current) setError(errorText(e))
    }
  }
  const removed = hidden && (
    <AdminNotice
      title="Your new invite is no longer shown."
      dismiss={connected ? () => setHidden(false) : undefined}
    >
      Sideband hides it when the connection drops. If you didn’t share it, revoke it and create a
      new one.
    </AdminNotice>
  )
  return (
    <AdminSurface
      secret={!!created}
      dirty={!created && (uses !== '1' || expiry !== '24')}
      className="admin-dialog invites-dialog"
      title={created || !view.canCreateInvites ? 'Invites' : 'Invite a friend'}
      busy={busy}
      waiting={paused}
      told={!!error || !!notice || hidden}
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
      ) : removed && !connected ? (
        removed
      ) : (
        <>
          <p className="invite-server">{serverName(server)}</p>
          <p>
            {view.canManageInvites ? 'All server invites' : 'Your invites'} · Codes are shown once
            when created and cannot be recovered later.
          </p>
          {removed}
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
                  readOnly={paused}
                  disabled={busy}
                />
              </label>
              <label>
                Expires after
                <select
                  value={expiry}
                  onChange={(e) => setExpiry(e.target.value)}
                  disabled={busy || paused}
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
                disabled={busy || paused || starting}
                type="submit"
              >
                Create invite
              </button>
              <small>Leave maximum uses blank for unlimited uses.</small>
            </form>
          )}
          {(lost || error) && <p role="alert">{lost ? interruption(connected) : error}</p>}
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
          {connected && !loading && rows.length === 0 && <p>No invites to display.</p>}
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
                          paused ||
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
                disabled={busy || paused}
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
