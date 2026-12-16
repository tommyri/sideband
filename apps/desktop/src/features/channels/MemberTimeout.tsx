import { X } from 'lucide-react'
import { useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { errorText } from '../../lib/errors'
import type { MemberView } from '../../lib/generated/MemberView'
import { moderateMember } from '../admin/moderation'
import { useDeadline, usePostingStatus } from './usePostingStatus'
import './room-settings.css'

type Props = { server: string; own: string; member: MemberView; serverName: string; busy: boolean }

export function MemberTimeout({ server, own, member, serverName, busy }: Props) {
  const status = usePostingStatus(server, own, { target: member.id })
  const [open, setOpen] = useState(false)
  const lifting = !!status.timeoutUntil
  const end = useDeadline(status.timeoutUntil)
  return (
    <>
      {lifting && (
        <div className="posting-notice text-timeout">
          <strong>Timed out until {end}</strong>
          <p>{status.reason || 'No reason given'}</p>
        </div>
      )}
      {status.error && <p role="alert">{status.error}</p>}
      <button
        className="button secondary"
        disabled={busy || !status.ready}
        onClick={() => setOpen(true)}
      >
        {lifting ? 'Lift timeout…' : 'Time out…'}
      </button>
      {open && (
        <TimeoutDialog
          server={server}
          member={member}
          serverName={serverName}
          busy={busy}
          end={end}
          reason={status.reason}
          close={() => setOpen(false)}
          refresh={status.refresh}
        />
      )}
    </>
  )
}

function TimeoutDialog({
  server,
  serverName,
  member,
  busy,
  end,
  reason,
  close,
  refresh,
}: Omit<Props, 'own'> & { end: string; reason: string; close: () => void; refresh: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [lifting] = useState(!!end)
  const [duration, setDuration] = useState(600)
  const [note, setNote] = useState('')
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const name = member.displayName || member.username
  const changed = lifting !== !!end
  useLayoutEffect(() => {
    const modal = dialog.current!
    modal.showModal()
    return () => modal.close()
  }, [])
  async function submit() {
    if (busy || saving || changed) return
    setSaving(true)
    setError('')
    try {
      await moderateMember(server, {
        kind: 'timeout',
        userId: member.id,
        reason: note.trim(),
        durationSeconds: lifting ? 0 : duration,
      })
      refresh()
      close()
    } catch (cause) {
      setError(errorText(cause))
      setSaving(false)
    }
  }
  return createPortal(
    <dialog
      className="room-settings timeout-dialog"
      ref={dialog}
      aria-labelledby="timeout-title"
      onKeyDown={(event) => event.stopPropagation()}
      onCancel={(event) => {
        event.preventDefault()
        event.stopPropagation()
        if (!saving) close()
      }}
    >
      <header>
        <div>
          <h2 id="timeout-title">
            {lifting ? 'Lift timeout for' : 'Time out'} {name}?
          </h2>
          <p>
            @{member.username} · {serverName}
          </p>
        </div>
        <button className="room-close" disabled={saving} onClick={close} aria-label="Close">
          <X size={18} />
        </button>
      </header>
      <form
        onSubmit={(event) => {
          event.preventDefault()
          void submit()
        }}
      >
        <fieldset className="room-fields" disabled={busy || saving || changed}>
          {changed ? (
            <p role="status">This member’s timeout changed. Close to see their current status.</p>
          ) : lifting ? (
            <>
              <strong>{name} can post again immediately. Channel slow mode still applies.</strong>
              <div>
                <p>Timed out until {end}</p>
                <p>{reason || 'No reason given'}</p>
              </div>
            </>
          ) : (
            <>
              <p>
                {name} can still read, use voice and continue existing DMs. They can’t post or edit
                in channels, react or start new DMs.
              </p>
              <label>
                Duration
                <select
                  autoFocus
                  value={duration}
                  onChange={(event) => setDuration(Number(event.target.value))}
                >
                  <option value={60}>1 minute</option>
                  <option value={600}>10 minutes</option>
                  <option value={3600}>1 hour</option>
                  <option value={86400}>1 day</option>
                </select>
              </label>
              <label>
                Reason (optional)
                <input
                  aria-label="Reason (optional)"
                  aria-describedby="timeout-privacy"
                  maxLength={500}
                  value={note}
                  onChange={(event) => setNote(event.target.value)}
                />
                <small id="timeout-privacy">{name} and moderators can see this reason.</small>
              </label>
            </>
          )}
          {error && <p role="alert">{error}</p>}
        </fieldset>
        <footer>
          <button
            type="button"
            className="button secondary"
            autoFocus={lifting}
            disabled={saving}
            onClick={close}
          >
            Cancel
          </button>
          <button type="submit" className="button primary" disabled={busy || saving || changed}>
            {lifting ? 'Lift timeout' : 'Time out'}
          </button>
        </footer>
      </form>
    </dialog>,
    document.body,
  )
}
