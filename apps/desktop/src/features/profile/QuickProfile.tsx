import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { AtSign, Monitor, X } from 'lucide-react'
import { isTauri } from '../../lib/tauri'
import { useAppStore } from '../../store/app-store'
import { currentVoice, useVoiceStore } from '../voice/store'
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
  const inVoice = useVoiceStore((s) => !!server && currentVoice(s)?.serverId === server.id)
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
  }, [slot, device])
  const connectedProfile =
    slot === 'primary' ? device : other && other.slot === slot ? other.profile : null
  const name = account
    ? connectedProfile?.name || account.displayName || account.username
    : device?.name || 'Your profile'
  const photo = account ? connectedProfile?.photo : device?.photo
  const presence = own?.presence ?? (account ? 'online' : 'offline')
  const presenceText =
    inVoice && presence === 'online'
      ? 'In voice'
      : presence.charAt(0).toUpperCase() + presence.slice(1)
  const trigger = useRef<HTMLButtonElement>(null)
  const dialog = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    if (isTauri()) void refreshProfileDetails().catch(() => {})
  }, [])
  useLayoutEffect(() => {
    const opener = trigger.current
    const panel = dialog.current
    if (!open || !opener || !panel) return
    panel.showModal()
    const position = () => {
      // Resizing can collapse Channels, hiding the dock behind its toggle.
      if (!opener.getClientRects().length) {
        setOpen(false)
        return
      }
      const left = Math.min(
        opener.getBoundingClientRect().left - 2,
        innerWidth - panel.offsetWidth - 8,
      )
      const bottom = Math.min(
        innerHeight - opener.getBoundingClientRect().top + 19,
        innerHeight - panel.offsetHeight - 8,
      )
      panel.style.left = `${Math.max(8, left)}px`
      panel.style.bottom = `${Math.max(8, bottom)}px`
    }
    position()
    const resize = new ResizeObserver(position)
    resize.observe(opener)
    resize.observe(panel)
    window.addEventListener('resize', position)
    return () => {
      resize.disconnect()
      window.removeEventListener('resize', position)
      if (panel.open) panel.close()
      if (opener.getClientRects().length) opener.focus({ preventScroll: true })
      else document.querySelector<HTMLButtonElement>('.room-channels-toggle')?.focus()
    }
  }, [open])
  function goTo(profileSection: 'device' | 'devices') {
    dialog.current?.close()
    trigger.current?.focus({ preventScroll: true })
    setOpen(false)
    openSettings('profile', { profileSection, profileId: slot ?? undefined })
  }
  return (
    <>
      <button
        ref={trigger}
        className="rail-avatar"
        aria-haspopup="dialog"
        aria-expanded={open}
        data-secondary-profile={secondary || undefined}
        aria-label={account || device ? `Open profile for ${name}` : 'Open profile'}
        aria-description={presenceText}
        title={name}
        onClick={() => {
          if (isTauri()) void refreshProfileDetails().catch(() => {})
          setOpen(true)
        }}
      >
        <span className="account-photo">
          <ProfileImage name={name} photo={photo} />
          <span className={`member-presence ${presence.replaceAll(' ', '-')}`} />
        </span>
        <span className="account-label">
          <strong>{name}</strong>
          <small>{presenceText}</small>
        </span>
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
          {!account && (
            <p id="quick-profile-context" className="quick-context">
              Device profile
            </p>
          )}
          <div className="quick-identity">
            {account && <ProfileImage name={name} photo={photo} />}
            <div>
              <h2 id="quick-profile-name">{name}</h2>
              {account && (
                <p id="quick-profile-context">
                  @{account.username} · {server && serverName(server)}
                </p>
              )}
            </div>
          </div>
          {account && device && (
            <div className="quick-device">
              <span>Device profile</span>
              <strong>{device.name}</strong>
            </div>
          )}
          <button className="quick-profile-settings" onClick={() => goTo('device')}>
            {account && <AtSign size={16} aria-hidden="true" />}
            {account ? 'Manage profile' : 'Profile settings'}
          </button>
          {account && device && (
            <button className="quick-profile-settings" onClick={() => goTo('devices')}>
              <Monitor size={16} aria-hidden="true" />
              Linked devices
            </button>
          )}
          {account && (
            <button
              className="icon-button quick-close"
              aria-label="Close profile"
              onClick={() => setOpen(false)}
            >
              <X size={20} />
            </button>
          )}
        </dialog>
      )}
    </>
  )
}
