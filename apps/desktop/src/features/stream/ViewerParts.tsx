import type { ReactNode } from 'react'
import { Pause } from 'lucide-react'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import { initials } from '../../lib/initials'
import type { Watching } from './api'

export function Tool({
  label,
  children,
  action,
  kind,
}: {
  label: string
  children: ReactNode
  action: () => void
  kind?: string
}) {
  return (
    <button
      type="button"
      className="viewer-tool"
      data-tool={kind}
      aria-label={label}
      title={label}
      onClick={action}
    >
      {children}
    </button>
  )
}

export function Video({
  picture,
  toggle,
  activate,
}: {
  picture: Pick<Watching, 'state' | 'pictureReady' | 'label'> & {
    name: string
    server?: string
    user?: string
  }
  toggle?: () => void
  activate?: () => void
}) {
  const { state, name, user, server } = picture
  const paused = state === 'private'
  const waiting = state === 'connecting' || state === 'reconnecting'
  return (
    <div
      className="viewer-picture"
      role={paused || waiting ? 'group' : 'img'}
      aria-label={name + '’s screen'}
      data-picture={picture.label}
      onDoubleClick={toggle}
      onClick={activate}
      data-waiting={paused || state === 'paused' || (waiting && !picture.pictureReady) || undefined}
    >
      {paused && (
        <span className="privacy-slate" role="status">
          <Pause size={20} fill="currentColor" aria-hidden="true" />
          Sharing paused
        </span>
      )}
      {waiting && (
        <span className="viewer-waiting" role="status">
          {server && user ? (
            <ParticipantAvatar name={name} user={user} server={server} />
          ) : (
            <span className="participant-avatar" data-color="sage" aria-hidden="true">
              {initials(name)}
            </span>
          )}
          {state === 'connecting' ? 'Connecting' : 'Reconnecting'} to {name}’s stream…
        </span>
      )}
    </div>
  )
}
