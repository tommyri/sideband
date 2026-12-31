import { useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import type { ModerationDevice } from '../../lib/generated/ModerationDevice'
import { errorText } from '../chat/api'
import { useAdminDialog } from '../settings/adminSection'
import { deleteMember, memberDevices, moderationPage, removeMemberDevice } from './moderation'
import { useSureWrite } from './useSureWrite'
import { ArrowLeft } from 'lucide-react'
import { useTime } from '../display/time'
import './member-access.css'

export type Person = {
  id: string
  name: string
  username: string
  banned: boolean
  administrator: boolean
}
/** A member connects with the computer they still have, to tell it apart. */
const refreshMs = 10_000

function Dialog({
  title,
  keep,
  children,
}: {
  title: string
  keep: () => void
  children: ReactNode
}) {
  const dialog = useAdminDialog()
  const id = useId()
  useLayoutEffect(() => {
    dialog.current?.querySelector<HTMLElement>('input, .button.secondary')?.focus()
  }, [dialog])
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
  serverName,
  connected,
  back,
  deleteAccount,
}: {
  person: Person
  server: string
  serverName: string
  connected: boolean
  back: () => void
  deleteAccount: () => void
}) {
  const { addedOn, dateTime } = useTime()
  const heading = useRef<HTMLHeadingElement>(null)
  const [devices, setDevices] = useState<ModerationDevice[]>()
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  // How many others there were when it was chosen, so an open dialog never
  // turns into the other one.
  const [target, setTarget] = useState<{ device: ModerationDevice; others: number }>()
  useLayoutEffect(() => heading.current?.focus({ preventScroll: true }), [])
  useEffect(() => {
    if (!connected) return
    let active = true
    const read = () =>
      memberDevices(server, person.id).then(
        (next) => {
          if (!active) return
          setDevices(next)
          setError('')
        },
        (e: unknown) => active && setError(errorText(e)),
      )
    void read()
    const timer = setInterval(() => void read(), refreshMs)
    return () => {
      active = false
      clearInterval(timer)
    }
  }, [server, person.id, connected])
  const added = (d: ModerationDevice) => `Added ${addedOn(Number(d.addedAt))}`
  const used = (d: ModerationDevice) =>
    d.connected
      ? 'Connected now'
      : d.lastUsedAt
        ? `Last used ${dateTime.format(Number(d.lastUsedAt))}`
        : 'Not signed in'
  return (
    <div className="member-devices">
      <button type="button" className="member-devices-back" onClick={back}>
        <ArrowLeft size={16} aria-hidden /> Back to members
      </button>
      <h3 ref={heading} tabIndex={-1}>
        {person.name}’s devices
      </h3>
      <p>
        Computers that can sign in as @{person.username} on {serverName}. The server doesn’t know
        their names. To tell them apart, ask {person.name} to connect with the one they still have.
      </p>
      {notice && (
        <p className="member-devices-notice" role="status">
          {notice}
        </p>
      )}
      {error && connected && <p role="alert">{error}</p>}
      {!devices && !error && connected && <p role="status">Loading devices…</p>}
      {devices?.length === 0 && <p>No device can sign in to this account.</p>}
      <ul className="device-list">
        {devices?.map((d) => (
          <li key={d.id} className="device-row">
            <span>
              <strong>{added(d)}</strong>
              <small className={d.connected ? 'member-device-connected' : undefined}>
                {used(d)}
              </small>
            </span>
            <button
              type="button"
              className="button secondary"
              aria-label={`Remove device ${added(d).toLowerCase()}`}
              disabled={!connected}
              onClick={() => {
                setNotice('')
                setTarget({ device: d, others: devices.length - 1 })
              }}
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
      {target && target.others > 0 && (
        <RemoveDevice
          person={person}
          server={server}
          serverName={serverName}
          connected={connected}
          device={target.device.id}
          description={`${added(target.device)} · ${used(target.device)}`}
          others={target.others}
          keep={() => setTarget(undefined)}
          done={() => {
            setDevices((v) => v?.filter((d) => d.id !== target.device.id))
            setNotice('Device removed.')
            setTarget(undefined)
            heading.current?.focus({ preventScroll: true })
          }}
        />
      )}
      {target?.others === 0 && (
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

function RemoveDevice({
  person,
  server,
  serverName,
  connected,
  device,
  description,
  others,
  keep,
  done,
}: {
  person: Person
  server: string
  serverName: string
  connected: boolean
  device: string
  description: string
  others: number
  keep: () => void
  done: () => void
}) {
  const { name } = person
  const { submit, saving, blocked, error, lost } = useSureWrite(connected, {
    act: () => removeMemberDevice(server, person.id, device),
    made: async () => !(await memberDevices(server, person.id)).some((d) => d.id === device),
    done,
  })
  return (
    <Dialog title={`Remove this device from ${name}’s account?`} keep={() => !saving && keep()}>
      <p className="device-offline">{description}</p>
      <p>
        It’s signed out of {serverName} straight away and can’t sign in as {name} again.{' '}
        {others === 1
          ? `${name}’s other device stays signed in.`
          : `${name}’s other devices stay signed in.`}
      </p>
      <p>
        It keeps messages and files it already downloaded. This only covers {serverName}, so {name}{' '}
        should also remove it in their own settings.
      </p>
      <Trouble connected={connected} lost={lost} error={error} />
      <div className="device-remove-actions">
        <button type="button" className="button secondary" disabled={saving} onClick={keep}>
          Keep device
        </button>
        <button
          type="button"
          className="button device-remove"
          disabled={blocked}
          onClick={() => void submit()}
        >
          {saving ? 'Removing…' : 'Remove device'}
        </button>
      </div>
    </Dialog>
  )
}

function Trouble({ connected, lost, error }: { connected: boolean; lost: string; error: string }) {
  const text = lost || (connected ? error : 'You’re offline. Reconnect to continue.')
  return text ? (
    <p className="member-access-error" role="alert">
      {text}
    </p>
  ) : null
}

export function DeleteAccount({
  person,
  server,
  connected,
  keep,
  openRoles,
  done,
}: {
  person: Person
  server: string
  connected: boolean
  keep: () => void
  openRoles: () => void
  done: () => void
}) {
  const [typed, setTyped] = useState('')
  const { submit, saving, blocked, error, lost } = useSureWrite(connected, {
    act: () => deleteMember(server, person.id),
    made: async () => {
      const query = person.username
      const page = await moderationPage({ serverId: server, bans: false, before: null, query })
      return page.members.some(({ id }) => id === person.id) ? false : page.nextCursor ? null : true
    },
    done,
  })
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
          <button type="button" className="button secondary" onClick={openRoles}>
            Open roles
          </button>
        </div>
      </Dialog>
    )
  return (
    <Dialog title={`Delete ${name}’s account?`} keep={() => !saving && keep()}>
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
        <input
          value={typed}
          disabled={saving}
          onChange={(e) => setTyped(e.target.value)}
          autoComplete="off"
        />
      </label>
      <Trouble connected={connected} lost={lost} error={error} />
      <div className="device-remove-actions">
        <button type="button" className="button secondary" disabled={saving} onClick={keep}>
          Keep account
        </button>
        <button
          type="button"
          className="button device-remove"
          disabled={blocked || typed !== username}
          onClick={() => void submit()}
        >
          {saving ? 'Deleting…' : 'Delete account'}
        </button>
      </div>
    </Dialog>
  )
}
