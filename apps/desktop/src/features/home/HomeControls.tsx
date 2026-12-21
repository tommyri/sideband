import { DEFAULT_PORT } from '../onboarding/validation'
import { account, handle } from './accounts'
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { ChevronDown, CircleHelp, X } from 'lucide-react'
import type { ServerSummary } from '../../lib/bindings'
import type { SavedMembership } from '../../lib/generated/SavedMembership'
import { serverName } from '../../lib/serverName'
import { ServerMark } from '../../components/ServerIdentity'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import { ProfileImage } from '../profile/ProfileImage'
import { welcomePage } from '../welcome/model'
import { useVoiceStore } from '../voice/store'
import arcade from '../../assets/home-arcade.png'
import radio from '../../assets/home-radio.png'
import mountains from '../../assets/home-mountains.png'
import city from '../../assets/home-city.png'

const covers = [arcade, radio, mountains, city]
export function Cover({ server, index }: { server?: ServerSummary; index: number }) {
  const [src, setSrc] = useState<string | null>(null)
  const id = server?.status.kind === 'connected' ? server.id : undefined
  useEffect(() => {
    if (!id) return
    let live = true
    void welcomePage(id)
      .then((page) => {
        if (live) setSrc(page.coverImage)
      })
      .catch(() => {})
    return () => {
      live = false
    }
  }, [id])
  return <img className="home-cover" src={(id && src) || covers[index % covers.length]} alt="" />
}

export function Identity({ server, index }: { server: ServerSummary; index: number }) {
  const name = serverName(server)
  const address =
    (server.host.includes(':') ? '[' + server.host + ']' : server.host) +
    (server.port === DEFAULT_PORT ? '' : ':' + server.port)
  return (
    <div className="home-identity" data-art={index % 4}>
      <ServerMark
        key={server.appearance?.revision}
        target={server}
        name={name}
        hasPublicIcon={server.status.kind === 'connected' && !!server.appearance?.hasPublicIcon}
      />
      <div>
        <h2 title={name}>{name}</h2>
        <span title={server.id}>{address}</span>
      </div>
    </div>
  )
}

export function Member({ member }: { member: SavedMembership }) {
  return (
    <span
      className="home-member"
      data-primary={member.profileId === 'primary'}
      title={member.name + ' ' + handle(member)}
    >
      <ProfileImage name={member.name} />
      <strong>{member.name}</strong>
      {member.username && <small>@{member.username}</small>}
    </span>
  )
}
export function DefaultField({
  server,
  open,
}: {
  server: ServerSummary
  open: (el: HTMLButtonElement) => void
}) {
  const { preferred, single, prompt } = account(server)
  const value = preferred ? (
    <Member member={preferred} />
  ) : (
    <span className="home-ask">
      <CircleHelp size={18} />
      {prompt}
    </span>
  )
  if (single) return <div className="home-select readonly">{value}</div>
  return (
    <button
      className="home-select"
      aria-label={
        'Default profile for ' +
        serverName(server) +
        ', ' +
        (preferred ? preferred.name + ' ' + handle(preferred) : prompt)
      }
      aria-haspopup="dialog"
      onClick={(e) => open(e.currentTarget)}
    >
      {value}
      <ChevronDown size={16} />
    </button>
  )
}

export function Status({
  server,
  onSwitch,
  detail = false,
}: {
  server: ServerSummary
  onSwitch: () => void
  detail?: boolean
}) {
  const { current, memberships } = account(server)
  const view = useVoiceStore((s) => s.views[server.id])
  const live = server.status.kind === 'connected'
  const identity = view?.ownIdentity
  const user = current ? handle(current) : identity?.username ? '@' + identity.username : ''
  const text = {
    disconnected: 'Disconnected',
    failed: 'Connection failed',
    connecting: 'Connecting…',
    restoring: 'Restoring…',
    reconnecting: 'Reconnecting…',
    connected: 'Connected',
  }[server.status.kind]
  const people = live && view ? [...new Set(view.participants.map((p) => p.userId))] : []
  return (
    <div className="home-status">
      <div className="home-session">
        <span className={'home-state ' + server.status.kind}>
          <span className={user && live ? 'home-full-status' : ''}>
            {text}
            {user && live ? ' as ' : ''}
          </span>
          {live && user}
        </span>
        {live && memberships.some((m) => m.profileId !== server.connectedProfileId) && (
          <button className={detail ? 'button secondary' : 'home-switch'} onClick={onSwitch}>
            Switch…
          </button>
        )}
      </div>
      {!detail && people.length > 0 && (
        <div className="home-activity">
          {people.slice(0, 2).map((id) => {
            const user = view?.members.find((m) => m.id === id)
            return (
              user && (
                <ParticipantAvatar
                  key={id}
                  server={server.id}
                  avatar={user.avatarId}
                  user={id}
                  name={user.displayName || user.username}
                />
              )
            )
          })}
          <span>{people.length} in voice</span>
        </div>
      )}
    </div>
  )
}

export function Modal({
  title,
  kind = '',
  anchor,
  close,
  busy = false,
  children,
}: {
  title: string
  kind?: string
  anchor?: HTMLButtonElement
  close: () => void
  busy?: boolean
  children: ReactNode
}) {
  const ref = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => {
    const modal = ref.current!
    const before = document.activeElement
    modal.showModal()
    const position = () => {
      if (!anchor?.isConnected) return
      const rect = anchor.getBoundingClientRect()
      const { offsetWidth: w, offsetHeight: h } = modal
      modal.style.left = Math.max(12, Math.min(rect.left, innerWidth - w - 12)) + 'px'
      const top = rect.bottom + h + 20 < innerHeight ? rect.bottom + 8 : rect.top - 8 - h
      modal.style.top = Math.max(12, Math.min(innerHeight - h - 12, top)) + 'px'
    }
    position()
    window.addEventListener('resize', position)
    modal.querySelector<HTMLElement>('[data-focus],input')?.focus()
    return () => {
      window.removeEventListener('resize', position)
      modal.close()
      if (before instanceof HTMLElement && before.isConnected) before.focus()
    }
  }, [anchor])
  return (
    <dialog
      ref={ref}
      aria-label={title}
      className={'home-modal ' + kind}
      onCancel={(e) => {
        e.preventDefault()
        if (!busy) close()
      }}
      onClick={(e) => {
        if (!busy && e.target === ref.current) close()
      }}
      onKeyDown={(e) => {
        if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
        const choices = Array.from(
          e.currentTarget.querySelectorAll<HTMLButtonElement>('button.home-choice:enabled'),
        )
        if (!choices.length) return
        e.preventDefault()
        const i = choices.indexOf(document.activeElement as HTMLButtonElement)
        choices[(i + (e.key === 'ArrowDown' ? 1 : -1) + choices.length) % choices.length]?.focus()
      }}
    >
      <div className="home-modal-body">
        <header>
          <h2>{title}</h2>
          {!anchor && (
            <button className="icon-button" disabled={busy} aria-label="Close" onClick={close}>
              <X size={20} />
            </button>
          )}
        </header>
        {children}
      </div>
    </dialog>
  )
}
