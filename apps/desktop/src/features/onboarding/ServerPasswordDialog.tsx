import { ServerIdentity } from '../../components/ServerIdentity'
import type { ProbeInput } from '../../lib/bindings'
import { initials } from '../../lib/initials'
import { useLayoutEffect, useRef, useState } from 'react'
import { forgetServerPassword, type PasswordInput, type PasswordProblem } from './serverPassword'
import './server-password.css'

type Props = {
  server: string
  target: ProbeInput
  profile: string
  username?: string
  saved?: { serverId: string; profileId: string }
  problem: PasswordProblem
  pending?: boolean
  submit: (input: PasswordInput) => void
  back: () => void
  cancel?: () => void
}

export function ServerPasswordDialog({
  server,
  target,
  profile,
  username,
  saved,
  problem,
  pending,
  submit,
  back,
  cancel,
}: Props) {
  const dialog = useRef<HTMLDialogElement>(null)
  const field = useRef<HTMLInputElement>(null)
  const [remember, setRemember] = useState(false)
  const [forgetting, setForgetting] = useState(false)
  const [notice, setNotice] = useState('')
  const stale = problem === 'stale' && saved
  const busy = pending || forgetting
  const [valid, setValid] = useState(false)
  useLayoutEffect(() => {
    const el = dialog.current!
    el.showModal()
    return () => el.close()
  }, [])
  useLayoutEffect(() => {
    if (!busy) field.current?.focus()
  }, [busy, problem])
  async function forget() {
    if (!saved) return
    setForgetting(true)
    try {
      await forgetServerPassword(saved.serverId, saved.profileId)
      back()
    } catch {
      setNotice('Could not forget this password. Check your system credential store.')
    } finally {
      setForgetting(false)
    }
  }
  return (
    <dialog
      ref={dialog}
      className="server-password-dialog"
      aria-labelledby="password-heading"
      onCancel={(e) => {
        e.preventDefault()
        e.stopPropagation()
        if (!busy) back()
      }}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault()
          e.stopPropagation()
          if (busy || !valid || !field.current) return
          const serverPassword = field.current.value
          field.current.value = ''
          setValid(false)
          submit({ serverPassword, rememberPassword: !!stale || remember })
        }}
      >
        <ServerIdentity name={server} target={target} hasPublicIcon={false} />
        <small>Server verified</small>
        <h2 id="password-heading">
          {stale ? 'Reconnect to' : 'Join'} {server}
        </h2>
        <div className="password-identity">
          <span aria-hidden="true">{initials(profile)}</span>
          <div>
            {profile}
            <small>{username && '@' + username + ' · '}On this computer</small>
          </div>
        </div>
        <div>
          {stale ? (
            <>
              <p role="alert">Your saved password no longer works. Reconnecting is paused.</p>
              <small>Ask the host for the new server password.</small>
            </>
          ) : (
            <>
              {problem === 'incorrect' ? (
                <p role="alert">Incorrect server password. Try again or ask the host.</p>
              ) : (
                <p>Ask the host for the server password.</p>
              )}
              <small>This password is separate from your profile.</small>
            </>
          )}
        </div>
        <label>
          Server password
          <input
            type="password"
            aria-invalid={problem !== 'required' && !valid}
            autoComplete="off"
            ref={field}
            disabled={busy}
            required
            onChange={(e) => {
              const value = e.currentTarget.value
              setValid(!!value.trim() && new TextEncoder().encode(value).length <= 256)
            }}
          />
        </label>
        {stale ? (
          <small>Your profile and membership are unchanged.</small>
        ) : (
          <div className="password-remember">
            <label>
              <input
                type="checkbox"
                disabled={busy}
                checked={remember}
                onChange={(e) => setRemember(e.target.checked)}
              />{' '}
              Remember password
            </label>
            <small>Only for {profile} on this computer.</small>
          </div>
        )}
        {notice && <p role="alert">{notice}</p>}
        <footer data-stale={stale ? true : undefined}>
          <button className="button primary" disabled={busy || !valid} type="submit">
            {stale ? 'Update and reconnect' : 'Join with profile'}
          </button>
          {stale ? (
            <button
              type="button"
              className="button secondary"
              disabled={busy}
              onClick={() => void forget()}
            >
              Forget password
            </button>
          ) : (
            <button type="button" className="button secondary" disabled={busy} onClick={back}>
              Back
            </button>
          )}
          <button
            type="button"
            className="button secondary"
            disabled={busy}
            onClick={cancel ?? back}
          >
            Cancel
          </button>
        </footer>
      </form>
    </dialog>
  )
}
