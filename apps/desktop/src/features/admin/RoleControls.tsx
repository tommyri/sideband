import { Search } from 'lucide-react'
import { useLayoutEffect, type ReactNode } from 'react'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import { memberName, type Editor } from './roles'
import { interrupted } from './useWrite'
import type { RoleMember } from '../../lib/generated/RoleMember'

export function RoleSearch({
  label,
  query,
  change,
  autoFocus = false,
  disabled = false,
}: {
  autoFocus?: boolean
  disabled?: boolean
  label: string
  query: string
  change: (query: string) => void
}) {
  return (
    <label className="role-search">
      <Search aria-hidden size={18} />
      <input
        autoFocus={autoFocus}
        type="search"
        aria-label={label}
        placeholder={label}
        disabled={disabled}
        value={query}
        onChange={(e) => change(e.target.value)}
      />
    </label>
  )
}

export function MemberAvatar({
  server,
  member,
  avatar,
}: {
  server: string
  member: RoleMember
  avatar?: string
}) {
  return (
    <ParticipantAvatar
      server={server}
      name={memberName(member.name)}
      user={member.id}
      avatar={avatar ?? null}
    />
  )
}

export function RoleHeading({
  title,
  detail,
  children,
}: {
  title: string
  detail: string
  children?: ReactNode
}) {
  return (
    <div className="role-heading">
      {children}
      <div>
        <h3>{title}</h3>
        <small>{detail}</small>
      </div>
    </div>
  )
}

export function RoleNote({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="role-note">
      <strong>{title}</strong>
      <p>{children}</p>
    </div>
  )
}

export function RoleFooter({
  editor,
  stale,
  summary,
  disabled,
  check,
  returnFocus = false,
  done = 'Done',
  create = false,
  exceptions = false,
  reading = false,
}: {
  editor: Editor
  stale?: string
  summary?: ReactNode
  disabled?: boolean
  check?: () => void
  returnFocus?: boolean
  done?: string
  create?: boolean
  exceptions?: boolean
  /** More of this item is still being read. */
  reading?: boolean
}) {
  const { dirty, busy, notice, failed, lost, conflict, close, reset, reload, report } = editor
  const warning =
    !lost && (stale || (conflict ? 'Changed on the server. Reload before saving.' : ''))
  const failure = failed !== null
  useLayoutEffect(() => {
    report({ reload: !!warning, reading })
    return () => report({ reload: false, reading: false })
  }, [report, warning, reading])
  return (
    <>
      {lost || warning || failure ? (
        <p className="role-status" role="alert">
          {lost || warning || [interrupted.failed, failed].filter(Boolean).join(' ')}
        </p>
      ) : (
        <div className="role-status" role="status" data-active={dirty || !!notice}>
          {notice || summary}
        </div>
      )}
      <div className="role-footer">
        {(dirty || create || warning) && (
          <button
            className="button secondary"
            type="button"
            disabled={busy}
            onClick={warning || create ? close : reset}
          >
            Cancel
          </button>
        )}
        {check && !warning && (
          <button
            className="button secondary"
            type="button"
            autoFocus={returnFocus}
            disabled={busy}
            onClick={check}
          >
            Check access
          </button>
        )}
        {warning ? (
          <button
            className="button primary"
            type="button"
            autoFocus
            disabled={busy}
            onClick={reload}
          >
            Reload {exceptions ? 'exceptions' : 'roles'}
          </button>
        ) : dirty || create ? (
          <button className="button primary" disabled={busy || disabled}>
            {failure ? 'Try again' : create ? 'Save role' : 'Save changes'}
          </button>
        ) : (
          <button type="button" className="button secondary" disabled={busy} onClick={close}>
            {done}
          </button>
        )}
      </div>
    </>
  )
}

export function Back({
  children,
  onClick,
  autoFocus = false,
  disabled = false,
}: {
  children: ReactNode
  onClick: () => void
  autoFocus?: boolean
  disabled?: boolean
}) {
  return (
    <div className="role-footer">
      <button
        className="button secondary"
        type="button"
        autoFocus={autoFocus}
        disabled={disabled}
        onClick={onClick}
      >
        {children}
      </button>
    </div>
  )
}
