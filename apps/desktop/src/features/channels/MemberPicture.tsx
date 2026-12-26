import { Maximize } from 'lucide-react'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { useMemberPhoto } from '../profile/MemberPhoto'
import { ParticipantAvatar } from './ParticipantAvatar'
import './member-picture.css'

// Photos chosen before they were kept at 512 px are 128 px. Any larger than
// this and they look blurred.
const smallest = 256

function LargePicture({
  name,
  username,
  url,
  close,
}: {
  name: string
  username: string
  url: string
  close: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [width, setWidth] = useState<number>()
  useLayoutEffect(() => {
    const node = dialog.current!
    node.showModal()
    return () => node.close()
  }, [])
  return (
    <dialog
      ref={dialog}
      className="connect-dialog onboarding-dialog member-picture"
      aria-label={`${name}’s picture`}
      // This sits inside the member card, which handles the same events.
      onCancel={(event) => {
        event.stopPropagation()
        event.preventDefault()
        close()
      }}
      onKeyDown={(event) => {
        event.stopPropagation()
        // Close is the only control.
        if (event.key === 'Tab') event.preventDefault()
      }}
    >
      <header>
        <div>
          <h2>{name}</h2>
          <p>@{username}</p>
        </div>
        <button aria-label="Close picture" className="icon-button" onClick={close}>
          ×
        </button>
      </header>
      <div className="member-picture-area">
        <img
          src={url}
          alt=""
          draggable={false}
          style={{ maxWidth: width }}
          onLoad={(event) => setWidth(Math.max(smallest, event.currentTarget.naturalWidth))}
        />
      </div>
    </dialog>
  )
}

/** The picture on a member's card. Initials cannot be opened. */
export function MemberPicture({
  server,
  user,
  name,
  username,
  avatar,
}: {
  server: string
  user: string
  name: string
  username: string
  avatar: string | null
}) {
  const { url, discard } = useMemberPhoto(server, user, avatar)
  const [viewed, setViewed] = useState('')
  const wrapper = useRef<HTMLDivElement>(null)
  // A picture that is removed or replaced closes the larger view.
  const open = !!url && viewed === url
  useEffect(() => {
    if (!open) return
    const card = wrapper.current?.closest('dialog')
    return () => {
      // The picture that had focus before can be gone by now.
      const picture = card?.querySelector<HTMLElement>('.member-picture-button')
      const target = picture ?? card?.querySelector<HTMLElement>('header .icon-button')
      target?.focus({ preventScroll: true })
    }
  }, [open])
  return (
    <div className="live-avatar" ref={wrapper}>
      {url ? (
        <button
          className="member-picture-button"
          aria-label={`View ${name}’s picture`}
          aria-haspopup="dialog"
          onClick={() => setViewed(url)}
        >
          <img className="member-photo" src={url} alt="" draggable={false} onError={discard} />
          <Maximize aria-hidden="true" size={18} />
        </button>
      ) : (
        <ParticipantAvatar server={server} name={name} user={user} avatar={avatar} />
      )}
      {open && (
        <LargePicture name={name} username={username} url={url} close={() => setViewed('')} />
      )}
    </div>
  )
}
