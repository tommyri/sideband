import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { ChevronRight, User } from 'lucide-react'
import { isTauri } from '../../lib/tauri'
import { openSettings } from '../settings/navigation'
import { refreshProfileDetails, useProfileDetails } from './details'
import { ProfileImage } from './ProfileImage'

export function QuickProfile({ presence }: { presence?: string }) {
  const [open, setOpen] = useState(false)
  const profile = useProfileDetails((s) => s.profile)
  const trigger = useRef<HTMLButtonElement>(null)
  const dialog = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    if (isTauri()) void refreshProfileDetails().catch(() => {})
  }, [])
  useLayoutEffect(() => {
    const opener = trigger.current
    const panel = dialog.current
    const rail = opener?.closest('nav')
    if (!open || !opener || !panel || !rail) return
    panel.showModal()
    const position = () => {
      const left = Math.min(
        rail.getBoundingClientRect().right + 10,
        innerWidth - panel.offsetWidth - 8,
      )
      const bottom = Math.min(
        innerHeight - opener.getBoundingClientRect().top + 6,
        innerHeight - panel.offsetHeight - 8,
      )
      panel.style.left = `${Math.max(8, left)}px`
      panel.style.bottom = `${Math.max(8, bottom)}px`
    }
    position()
    const resize = new ResizeObserver(position)
    resize.observe(rail)
    resize.observe(panel)
    window.addEventListener('resize', position)
    return () => {
      resize.disconnect()
      window.removeEventListener('resize', position)
      if (panel.open) panel.close()
      opener.focus({ preventScroll: true })
    }
  }, [open])
  const name = profile?.name || 'Your profile'
  return (
    <>
      <button
        ref={trigger}
        className="rail-avatar"
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-label={profile ? `Open profile for ${name}` : 'Open profile'}
        title={name}
        onClick={() => {
          if (isTauri()) void refreshProfileDetails().catch(() => {})
          setOpen(true)
        }}
      >
        <ProfileImage name={name} photo={profile?.photo} />
        {presence === 'online' && <span className="presence-dot" />}
      </button>
      {open && (
        <dialog
          ref={dialog}
          className="quick-profile"
          aria-labelledby="quick-profile-name"
          onCancel={(event) => {
            event.preventDefault()
            setOpen(false)
          }}
          onClick={(event) => {
            if (event.target !== event.currentTarget) return
            const rect = event.currentTarget.getBoundingClientRect()
            if (
              event.clientX < rect.left ||
              event.clientX > rect.right ||
              event.clientY < rect.top ||
              event.clientY > rect.bottom
            )
              setOpen(false)
          }}
        >
          <div className="quick-identity">
            <ProfileImage name={name} photo={profile?.photo} />
            <div>
              <h2 id="quick-profile-name">{name}</h2>
              <p>Your Sideband profile</p>
            </div>
          </div>
          <button
            className="quick-profile-settings"
            onClick={() => {
              dialog.current?.close()
              trigger.current?.focus({ preventScroll: true })
              setOpen(false)
              openSettings('profile')
            }}
          >
            <User size={16} aria-hidden="true" />
            Profile settings
            <ChevronRight size={18} aria-hidden="true" />
          </button>
        </dialog>
      )}
    </>
  )
}
