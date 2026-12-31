import { useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { ArrowLeft } from 'lucide-react'
import { useTime } from '../display/time'
import { invokeBridge } from '../../lib/tauri'
import './member-access.css'

export type Person = {
  id: string
  name: string
  username: string
  banned: boolean
  administrator: boolean
}
type Device = { id: string; addedAt: number; lastUsedAt: number | null; connected: boolean }

function Dialog({
  title,
  keep,
  children,
}: {
  title: string
  keep: () => void
  children: ReactNode
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const id = useId()
  useLayoutEffect(() => {
    const element = dialog.current
    element?.showModal()
    element?.querySelector<HTMLElement>('input, .button.secondary')?.focus()
    return () => element?.close()
  }, [])
  return (
    <dialog
      ref={dialog}
      className="device-remove-dialog member-access-dialog"
      aria-labelledby={id}
      onCancel={(e) => {
        e.preventDefault()
        e.stopPropagation()
        keep()
      }}
    >
      <h2 id={id}>{title}</h2>
      {children}
    </dialog>
  )
}

export function MemberDevices({
  person,
  server,
  back,
  deleteAccount,
}: {
  person: Person
  server: string
  back: () => void
  deleteAccount: () => void
}) {
  const { shortDay, dateTime } = useTime()
  const [devices, setDevices] = useState<Device[]>([])
  const [target, setTarget] = useState<Device>()
  const [notice, setNotice] = useState('')
  useEffect(() => {
    void invokeBridge<Device[]>('member_devices', { userId: person.id }).then(setDevices)
  }, [person.id])
  const used = (d: Device) =>
    d.connected
      ? 'Connected now'
      : d.lastUsedAt
        ? `Last used ${dateTime.format(d.lastUsedAt)}`
        : 'Not used in the last 90 days'
  const only = devices.length === 1
  return (
    <div className="member-devices">
      <button type="button" className="member-devices-back" onClick={back}>
        <ArrowLeft size={16} aria-hidden /> Back to members
      </button>
      <h3>{person.name}’s devices</h3>
      <p>
        Computers that can sign in as @{person.username} on {server}. The server doesn’t know their
        names. To tell them apart, ask {person.name} to connect with the one they still have.
      </p>
      {notice && (
        <p className="member-devices-notice" role="status">
          {notice}
        </p>
      )}
      <ul className="device-list">
        {devices.map((d) => (
          <li key={d.id} className="device-row">
            <span>
              <strong>Added {shortDay.format(d.addedAt)}</strong>
              <small className={d.connected ? 'member-device-connected' : undefined}>
                {used(d)}
              </small>
            </span>
            <button
              type="button"
              className="button secondary"
              aria-label={`Remove device added ${shortDay.format(d.addedAt)}`}
              onClick={() => setTarget(d)}
            >
              Remove
            </button>
          </li>
        ))}
      </ul>
      <p>
        {person.name} can also do this themselves from another computer, in Settings → Profile and
        devices. Most computers have a name there.
      </p>
      {target && !only && (
        <Dialog
          title={`Remove this device from ${person.name}’s account?`}
          keep={() => setTarget(undefined)}
        >
          <p className="device-offline">
            Added {shortDay.format(target.addedAt)} · {used(target)}
          </p>
          <p>
            It’s signed out of {server} straight away and can’t sign in as {person.name} again.{' '}
            {devices.length === 2
              ? `${person.name}’s other device stays signed in.`
              : `${person.name}’s other devices stay signed in.`}
          </p>
          <p>
            It keeps messages and files it already downloaded. This only covers {server}, so{' '}
            {person.name} should also remove it in their own settings.
          </p>
          <div className="device-remove-actions">
            <button type="button" className="button secondary" onClick={() => setTarget(undefined)}>
              Keep device
            </button>
            <button
              type="button"
              className="button device-remove"
              onClick={() => {
                setDevices((v) => v.filter((d) => d.id !== target.id))
                setNotice('Device removed.')
                setTarget(undefined)
              }}
            >
              Remove device
            </button>
          </div>
        </Dialog>
      )}
      {target && only && (
        <Dialog title={`This is ${person.name}’s only device`} keep={() => setTarget(undefined)}>
          <p>
            Without it, {person.name} could never sign in to this account again, not even with a
            backup.
          </p>
          <p>
            <strong>{person.name} has a backup:</strong> ask them to restore it on another computer
            and connect. Both devices then show here, and you can remove the lost one.
          </p>
          <p>
            <strong>No backup:</strong> delete the account and invite {person.name} again. They
            start over as a new member.
          </p>
          <div className="device-remove-actions">
            <button type="button" className="button secondary" onClick={() => setTarget(undefined)}>
              Close
            </button>
            <button type="button" className="button device-remove" onClick={deleteAccount}>
              Delete account…
            </button>
          </div>
        </Dialog>
      )}
    </div>
  )
}

export function DeleteAccount({
  person,
  keep,
  remove,
}: {
  person: Person
  keep: () => void
  remove: () => void
}) {
  const [typed, setTyped] = useState('')
  const { name, username } = person
  if (person.administrator)
    return (
      <Dialog title={`${name} is an administrator`} keep={keep}>
        <p>
          An administrator’s account can’t be deleted. Take away {name}’s administrator role first,
          then delete the account.
        </p>
        <div className="device-remove-actions">
          <button type="button" className="button secondary" onClick={keep}>
            Close
          </button>
          <button type="button" className="button secondary" onClick={keep}>
            Open roles
          </button>
        </div>
      </Dialog>
    )
  return (
    <Dialog title={`Delete ${name}’s account?`} keep={keep}>
      <p className="device-offline">
        {name} is signed out on every device and loses their roles. This can’t be undone.
      </p>
      <ul>
        <li>Their messages and files stay, shown as from “Deleted member”.</li>
        <li>Group conversations with nobody else left are deleted.</li>
        <li>Invites they created stop working.</li>
      </ul>
      {person.banned ? (
        <p className="member-access-warning">
          {name} is banned. Deleting the account also ends the ban, so {name} could join again. Keep
          the account to keep them out.
        </p>
      ) : (
        <p>
          {name} can join again as a new member, also with the name @{username}. To keep someone
          out, ban them instead.
        </p>
      )}
      <label>
        Type {username} to confirm
        <input value={typed} onChange={(e) => setTyped(e.target.value)} autoComplete="off" />
      </label>
      <div className="device-remove-actions">
        <button type="button" className="button secondary" onClick={keep}>
          Keep account
        </button>
        <button
          type="button"
          className="button device-remove"
          disabled={typed !== username}
          onClick={remove}
        >
          Delete account
        </button>
      </div>
    </Dialog>
  )
}
