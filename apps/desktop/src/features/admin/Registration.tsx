import { useLayoutEffect, useRef, type RefObject } from 'react'
import type { ServerSettingsFields as Fields } from '../../lib/generated/ServerSettingsFields'

import type { accessConfirmation } from './serverSettingsModel'
export function AccessConfirmation({
  warning,
  cancel,
  accept,
}: {
  warning: NonNullable<ReturnType<typeof accessConfirmation>>
  cancel: () => void
  accept: () => void
}) {
  const ref = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => {
    const el = ref.current!
    el.showModal()
    return () => el.close()
  }, [])
  return (
    <dialog
      ref={ref}
      className="admin-dialog registration-confirm"
      aria-labelledby="access-title"
      aria-describedby="access-detail"
      onCancel={(e) => {
        e.preventDefault()
        e.stopPropagation()
        cancel()
      }}
    >
      <h3 id="access-title">{warning.title}</h3>
      <p id="access-detail">{warning.detail}</p>
      <div className="server-settings-actions">
        <button className="button secondary" onClick={cancel}>
          Cancel
        </button>
        <button className="button primary" onClick={accept}>
          {warning.action}
        </button>
      </div>
    </dialog>
  )
}

export function Registration({
  fields,
  initial,
  update,
  inputRef,
  password,
  setPassword,
  paused,
}: {
  fields: Fields
  initial: Fields
  update: (next: Fields) => void
  inputRef: RefObject<HTMLSelectElement | null>
  password: string | null
  setPassword: (next: string | null) => void
  paused: boolean
}) {
  const mode = fields.registrationMode
  const required = fields.serverPasswordRequired
  const replacing = initial.serverPasswordRequired
  const tooLong = password !== null && new TextEncoder().encode(password).length > 256
  return (
    <>
      <label>
        Registration
        <select
          ref={inputRef}
          value={mode}
          disabled={paused}
          onChange={(e) => {
            const registrationMode = e.target.value
            setPassword(null)
            update({
              ...fields,
              registrationMode,
              serverPasswordRequired: registrationMode === 'open' && initial.serverPasswordRequired,
            })
          }}
        >
          <option value="invite">Invite only</option>
          <option value="open">Open</option>
          <option value="closed">Closed</option>
        </select>
        <small>
          {mode === 'closed'
            ? 'New accounts cannot register, even with an invite. Existing members can still sign in.'
            : mode === 'invite'
              ? 'New members need a valid invite. Anyone with an invite can register until it expires or is revoked.'
              : required
                ? 'Anyone with the address and password can join.'
                : 'Anyone with the address can join. No invite or server password needed.'}
        </small>
      </label>
      {mode === 'closed' && initial.registrationMode !== 'closed' && (
        <p role="note">
          Saving will pause new registrations immediately. Existing invites are kept and work again
          if you reopen registration.
        </p>
      )}
      {mode === 'open' && (
        <>
          <label className="server-public-icon">
            <input
              type="checkbox"
              checked={required}
              disabled={paused}
              onChange={(e) => {
                update({ ...fields, serverPasswordRequired: e.target.checked })
                setPassword(e.target.checked && !replacing ? '' : null)
              }}
            />
            Require a server password
            {!required && !replacing && (
              <small>If enabled, members need the password every time they connect.</small>
            )}
          </label>
          {required &&
            (password !== null || !replacing ? (
              <label>
                {replacing ? 'New server password' : 'Server password'}
                <input
                  type="password"
                  autoComplete="new-password"
                  value={password ?? ''}
                  readOnly={paused}
                  onChange={(e) => setPassword(e.target.value)}
                  required
                />
                <small>
                  {replacing
                    ? 'Members stay connected. Give them the new password before they reconnect.'
                    : 'Share it privately. Sideband won’t include it in invitations.'}
                </small>
                {tooLong && (
                  <span role="alert">Choose a shorter password (up to 256 UTF-8 bytes).</span>
                )}
              </label>
            ) : (
              <div>
                <button
                  type="button"
                  className="button secondary"
                  disabled={paused}
                  onClick={() => setPassword('')}
                >
                  Change password
                </button>
                <p>Everyone needs the password each time they connect.</p>
              </div>
            ))}
        </>
      )}
      {replacing && !required && <p role="note">Saving will remove the shared password.</p>}
    </>
  )
}
