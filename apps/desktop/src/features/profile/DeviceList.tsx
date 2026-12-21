import { useTime } from '../display/time'
import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { useAppStore } from '../../store/app-store'
import type { DevicesView } from '../../lib/generated/DevicesView'
import type { PendingRemoval } from '../../lib/generated/PendingRemoval'
import {
  listDevices,
  onDevicesChanged,
  removeDevice,
  removeUnrecognizedDevice,
  retryDeviceRemovals,
} from './devicesApi'
import { useTaskHeadings } from './headingLevel'
import { listNames } from './deviceNames'
import './device-list.css'

type Target =
  | { kind: 'named'; id: string; name: string }
  | { kind: 'unrecognized'; serverId: string; serverName: string; key: string }

function message(error: unknown) {
  if (error && typeof error === 'object' && 'message' in error && typeof error.message === 'string')
    return error.message
  return 'Could not update the device list. Check the connection and try again.'
}

function targetKey(target: Target) {
  return target.kind === 'named' ? target.id : `${target.serverId}/${target.key}`
}

export function DeviceList({
  onManageBackup,
  profileId,
}: {
  profileId?: string
  onManageBackup: () => void
}) {
  const { shortDay } = useTime()
  const { Title } = useTaskHeadings()
  const heading = useRef<HTMLHeadingElement>(null)
  const list = useRef<HTMLUListElement>(null)
  const [view, setView] = useState<DevicesView | null>(null)
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [confirming, setConfirming] = useState<Target | null>(null)
  const [announcement, setAnnouncement] = useState('')
  const pending = useRef<PendingRemoval[]>([])
  const focusAfter = useRef<string | null>(null)
  const connected = useAppStore(
    useShallow((s) => s.servers.filter((v) => v.status.kind === 'connected').map((v) => v.id)),
  )

  const show = useCallback((next: DevicesView) => {
    const finished = pending.current.filter((r) => !next.removals.some((n) => n.id === r.id))
    pending.current = next.removals
    setView(next)
    setError('')
    if (finished.length) {
      setAnnouncement(`${listNames(finished.map((r) => r.name))} removed from all servers`)
      heading.current?.focus()
    }
  }, [])

  const refresh = useCallback(() => {
    void listDevices(profileId).then(show, (e: unknown) => setError(message(e)))
  }, [profileId, show])

  useEffect(() => {
    refresh()
    const stop = onDevicesChanged(refresh)
    return () => void stop.then((unlisten) => unlisten())
  }, [refresh])

  // After a removal starts or a dialog closes, return focus to the row.
  useLayoutEffect(() => {
    const key = focusAfter.current
    if (!key || confirming) return
    focusAfter.current = null
    const row = list.current?.querySelector<HTMLElement>(`[data-device="${CSS.escape(key)}"]`)
    const target = row?.querySelector<HTMLElement>('button') ?? row
    ;(target ?? heading.current)?.focus()
  }, [view, confirming])

  async function run(action: () => Promise<DevicesView>, focus?: string) {
    setBusy(true)
    try {
      const next = await action()
      if (focus) focusAfter.current = focus
      show(next)
    } catch (e) {
      setError(message(e))
    } finally {
      setBusy(false)
    }
  }

  function confirmRemoval(target: Target) {
    // Focus the row once the list shows the removal, not the row being replaced.
    focusAfter.current = null
    setConfirming(null)
    void run(
      () =>
        target.kind === 'named'
          ? removeDevice(target.id, profileId)
          : removeUnrecognizedDevice(target.serverId, target.key, profileId),
      targetKey(target),
    )
  }

  return (
    <section className="device-list" aria-labelledby="device-list-title">
      <Title tabIndex={-1} ref={heading} id="device-list-title" className="profile-task-title">
        Devices
      </Title>
      <p className="device-intro">
        {view
          ? `Computers that can use ${view.profile}’s profile. Remove one you’ve lost or no longer use.`
          : 'Computers that can use this profile.'}
      </p>
      <p className="device-status" role="status">
        {announcement}
      </p>
      {error && <p role="alert">{error}</p>}
      {!view && !error && <p>Loading devices…</p>}
      {view && (
        <ul ref={list}>
          {view.devices.map((device) => (
            <li key={device.id} className="device-row" data-device={device.id}>
              <span>
                <strong>{device.name}</strong>
                <small>
                  {device.current
                    ? `This device · ${device.platform}`
                    : device.linkedAt
                      ? `${device.platform} · Linked ${shortDay.format(device.linkedAt)}`
                      : device.platform}
                </small>
              </span>
              {!device.current && (
                <button
                  type="button"
                  className="button secondary"
                  disabled={busy}
                  aria-label={`Remove ${device.name}`}
                  onClick={() => {
                    focusAfter.current = device.id
                    setConfirming({ kind: 'named', id: device.id, name: device.name })
                  }}
                >
                  Remove
                </button>
              )}
            </li>
          ))}
          {view.removals.map((removal) => (
            <li
              key={removal.id}
              className="device-row pending"
              data-device={removal.id}
              tabIndex={-1}
            >
              <span>
                <strong>{removal.name}</strong>
                <small className="device-pending">
                  Removal pending on {removal.pending.length} offline server
                  {removal.pending.length === 1 ? '' : 's'}
                </small>
                {removal.pending.map((server) => (
                  <small key={server.id}>{server.name} · waiting to reconnect</small>
                ))}
                {removal.removed.slice(0, 1).map((server) => (
                  <small key={server.id}>{server.name} · removed</small>
                ))}
                {removal.removed.length > 1 && (
                  <small>
                    + {removal.removed.length - 1} more server
                    {removal.removed.length === 2 ? '' : 's'} · removed
                  </small>
                )}
              </span>
              <button
                type="button"
                className="button secondary"
                disabled={busy}
                onClick={() => {
                  focusAfter.current = removal.id
                  void run(() => retryDeviceRemovals(profileId))
                }}
              >
                Check again
              </button>
            </li>
          ))}
          {view.unrecognized.map((device) => {
            const target: Target = {
              kind: 'unrecognized',
              serverId: device.serverId,
              serverName: device.serverName,
              key: device.key,
            }
            return (
              <li key={targetKey(target)} className="device-row" data-device={targetKey(target)}>
                <span>
                  <strong>Unrecognized device · {device.serverName}</strong>
                  <small>
                    Linked {shortDay.format(device.linkedAt)} · not named in your sync copy
                  </small>
                </span>
                <button
                  type="button"
                  className="button secondary"
                  disabled={busy}
                  aria-label={`Remove unrecognized device on ${device.serverName}`}
                  onClick={() => {
                    focusAfter.current = targetKey(target)
                    setConfirming(target)
                  }}
                >
                  Remove
                </button>
              </li>
            )
          })}
        </ul>
      )}
      {view?.backupNotice && (
        <div className="device-backup-notice">
          <p>Save a new backup. Older backups can’t link a new computer.</p>
          <button type="button" className="button secondary" onClick={onManageBackup}>
            Manage backup
          </button>
        </div>
      )}
      {confirming && view && (
        <RemoveDeviceDialog
          target={confirming}
          profile={view.profile}
          staying={view.devices
            .filter((d) => d.current || (confirming.kind === 'named' && d.id !== confirming.id))
            .filter((d) => confirming.kind === 'named' || d.current)
            .map((d) => d.name)}
          offline={(confirming.kind === 'named'
            ? view.servers
            : view.servers.filter((s) => s.id === confirming.serverId)
          )
            .filter((s) => !connected.includes(s.id))
            .map((s) => s.name)}
          onKeep={() => setConfirming(null)}
          onRemove={() => confirmRemoval(confirming)}
        />
      )}
    </section>
  )
}

function RemoveDeviceDialog({
  target,
  profile,
  staying,
  offline,
  onKeep,
  onRemove,
}: {
  target: Target
  profile: string
  staying: string[]
  offline: string[]
  onKeep: () => void
  onRemove: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const keep = useRef<HTMLButtonElement>(null)
  const id = useId()
  useLayoutEffect(() => {
    const element = dialog.current
    element?.showModal()
    keep.current?.focus()
    return () => element?.close()
  }, [])
  const named = target.kind === 'named'
  const name = named ? target.name : 'this device'
  const title = named ? `Remove ${target.name}?` : `Remove this device from ${target.serverName}?`
  const detail = named
    ? `${target.name} will lose access to ${profile}’s memberships on every server. ${listNames(staying)} ${staying.length === 1 ? 'stays' : 'stay'} linked.`
    : `This device will lose access to ${profile}’s membership on ${target.serverName}. No computer names it in your sync copy, so it may be a lost computer or an older Sideband installation.`
  return (
    <dialog
      ref={dialog}
      className="device-remove-dialog"
      aria-labelledby={id}
      aria-describedby={`${id}-detail`}
      onCancel={(event) => {
        event.preventDefault()
        event.stopPropagation()
        onKeep()
      }}
    >
      <h2 id={id}>{title}</h2>
      <div id={`${id}-detail`}>
        <p>{detail}</p>
        {offline.length > 0 && (
          <p className="device-offline">
            {offline.length === 1
              ? `${offline[0]} is offline. It applies the removal when it reconnects.`
              : `${listNames(offline)} are offline. They apply the removal when they reconnect.`}
          </p>
        )}
        <p>
          {named ? target.name : 'It'} keeps messages and files it already downloaded. Backups made
          before this removal can’t link a new computer, so save a new backup afterwards.
        </p>
      </div>
      <div className="device-remove-actions">
        <button ref={keep} type="button" className="button secondary" onClick={onKeep}>
          Keep device
        </button>
        <button type="button" className="button device-remove" onClick={onRemove}>
          {named ? `Remove ${name}` : 'Remove device'}
        </button>
      </div>
    </dialog>
  )
}
