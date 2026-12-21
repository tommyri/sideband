import { useEffect, useRef, useState } from 'react'
import { X } from 'lucide-react'
import type { ProbeInput } from '../../lib/bindings'
import { refreshServers } from '../../store/app-store'
import { friendlyError } from '../onboarding/validation'
import { requestSettingsLeave } from '../settings/navigation'
import { refreshProfileDetails } from './details'
import { TaskHeadingLevel } from './headingLevel'
import { PairingDialog } from './pairing/PairingDialog'
import { ProfileBackup } from './ProfileBackup'
import './profile-settings.css'

// Standalone entry points from an invitation, an OS pairing link or the first
// message. The full Settings window hosts ProfileManager instead.
type Props = {
  initialSection: 'restore' | 'join' | 'backup'
  invitation?: string
  destination?: { name: string; target: ProbeInput; hasInvite: boolean }
  close: () => void
  onRestored?: (name: string) => void
}

function destinationCaption(destination: Props['destination']) {
  const host = destination?.target.host
  return destination && host
    ? destination.name +
        ' · ' +
        (host.includes(':') ? '[' + host + ']' : host) +
        ':' +
        destination.target.port +
        (destination.hasInvite ? ' · Invitation ready' : '')
    : 'Profile and devices'
}

export function ProfileSettings(props: Props) {
  if (props.initialSection === 'join')
    return (
      <PairingDialog
        initial="join"
        invitation={props.invitation}
        destination={props.destination && destinationCaption(props.destination)}
        onRestored={props.onRestored}
        close={props.close}
      />
    )
  return <BackupDialog {...props} />
}

function BackupDialog({ initialSection, destination, close, onRestored }: Props) {
  const firstBackup = initialSection === 'backup'
  const fullScreen = firstBackup || (!!destination && initialSection === 'restore')
  const [installing, setInstalling] = useState(false)
  const [error, setError] = useState('')
  const dialog = useRef<HTMLDialogElement>(null)
  const installed = useRef<string | undefined>(undefined)
  const caption = destinationCaption(destination)
  useEffect(() => {
    const trigger = document.activeElement
    const modal = dialog.current
    modal?.showModal()
    modal?.querySelector<HTMLElement>('h2')?.focus()
    return () => {
      modal?.close()
      if (trigger instanceof HTMLElement && trigger.isConnected) trigger.focus()
    }
  }, [])
  async function complete(name?: string) {
    if (!name) {
      close()
      return
    }
    void refreshProfileDetails().catch(() => {})
    try {
      await refreshServers()
      if (dialog.current) (onRestored ?? close)(name)
    } catch (e) {
      setError(friendlyError(e))
    }
  }
  function dismiss() {
    if (!installing) requestSettingsLeave(() => void complete(installed.current))
  }
  function remember(name: string) {
    installed.current = name
  }
  return (
    <dialog
      className={fullScreen ? 'first-backup' : 'profile-settings'}
      data-joining={!!destination || undefined}
      ref={dialog}
      aria-labelledby={fullScreen ? undefined : 'profile-settings-title'}
      aria-label={firstBackup ? 'Profile backup' : fullScreen ? 'Profile recovery' : undefined}
      onCancel={(event) => {
        if (event.target === event.currentTarget) {
          event.preventDefault()
          event.stopPropagation()
          dismiss()
        }
      }}
    >
      <TaskHeadingLevel.Provider value={fullScreen ? 2 : 3}>
        {!fullScreen && (
          <header>
            {destination && (
              <span className="join-brand">
                <img src="/brand/sideband-mark.svg" width="28" height="28" alt="" />
                Sideband
              </span>
            )}
            <h2 id="profile-settings-title" tabIndex={-1}>
              {caption}
            </h2>
            <button
              type="button"
              className="profile-close"
              disabled={installing}
              aria-label="Close profile settings"
              onClick={dismiss}
            >
              <X size={19} />
            </button>
          </header>
        )}
        <div className={fullScreen ? undefined : 'profile-settings-content'}>
          {error && <p role="alert">{error}</p>}
          {firstBackup && <ProfileBackup fromChat onCancel={close} />}
          {initialSection === 'restore' && (
            <ProfileBackup
              initialMode="restore"
              destination={
                destination && { name: destination.name, hasInvite: destination.hasInvite, caption }
              }
              onInstalling={setInstalling}
              onInstalled={remember}
              onCancel={close}
              onDone={(name) => void complete(name)}
            />
          )}
        </div>
      </TaskHeadingLevel.Provider>
    </dialog>
  )
}
