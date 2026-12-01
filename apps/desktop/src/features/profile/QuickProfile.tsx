import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { ChevronRight } from 'lucide-react'
import { isTauri } from '../../lib/tauri'
import { useAppStore } from '../../store/app-store'
import { useVoiceStore } from '../voice/store'
import { openSettings } from '../settings/navigation'
import {
  getProfileDetails,
  refreshProfileDetails,
  useProfileDetails,
  type ProfileDetails,
} from './details'
import { ProfileImage } from './ProfileImage'
import { serverName } from '../../lib/serverName'

export function QuickProfile() {
  const [open, setOpen] = useState(false)
  const device = useProfileDetails((s) => s.profile)
  const server = useAppStore((s) => s.servers.find((entry) => entry.id === s.selectedServerId))
  const view = useVoiceStore((s) =>
    server?.status.kind === 'connected' ? s.views[server.id] : undefined,
  )
  const identity = view?.ownIdentity
  const own = view?.members.find((member) => member.id === view.ownUserId)
  const account = identity ?? own
  const slot = identity?.profileId
  const secondary = !!slot && slot !== 'primary'
  const [other, setOther] = useState<{ slot: string; profile: ProfileDetails | null } | null>(null)
  useEffect(() => {
    if (!slot || slot === 'primary') return
    let current = true
    void getProfileDetails(slot)
      .then((profile) => {
        if (current) setOther({ slot, profile })
      })
      .catch(() => {
        if (current) setOther({ slot, profile: null })
      })
    return () => {
      current = false
    }
  }, [slot])
  const connectedProfile =
    slot === 'primary' ? device : other && other.slot === slot ? other.profile : null
  const name = account
    ? connectedProfile?.name || account.displayName || account.username
    : device?.name || 'Your profile'
  const photo = account ? connectedProfile?.photo : device?.photo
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
  return (
    <>
      <button
        ref={trigger}
        className="rail-avatar"
        aria-haspopup="dialog"
        aria-expanded={open}
        data-secondary-profile={secondary || undefined}
        aria-label={account || device ? `Open profile for ${name}` : 'Open profile'}
        title={name}
        onClick={() => {
          if (isTauri()) void refreshProfileDetails().catch(() => {})
          setOpen(true)
        }}
      >
        <ProfileImage name={name} photo={photo} />
        {own?.presence === 'online' && <span className="presence-dot" />}
      </button>
      {open && (
        <dialog
          ref={dialog}
          className="quick-profile"
          data-connected={!!account}
          data-secondary-profile={secondary || undefined}
          aria-labelledby="quick-profile-name"
          aria-describedby="quick-profile-context"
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
          <p id="quick-profile-context" className="quick-context">
            {account ? `Connected to ${server && serverName(server)}` : 'Device profile'}
          </p>
          <div className="quick-identity">
            {account && <ProfileImage name={name} photo={photo} />}
            <div>
              <h2 id="quick-profile-name">{name}</h2>
              {account && <p>@{account.username}</p>}
            </div>
          </div>
          <button
            className="quick-profile-settings"
            onClick={() => {
              dialog.current?.close()
              trigger.current?.focus({ preventScroll: true })
              setOpen(false)
              openSettings('profile', { profileSection: 'device' })
            }}
          >
            <span>
              {account
                ? device
                  ? `Device profile · ${device.name}`
                  : 'Device profile'
                : 'Profile settings'}
            </span>
            <ChevronRight size={18} aria-hidden="true" />
          </button>
        </dialog>
      )}
    </>
  )
}
