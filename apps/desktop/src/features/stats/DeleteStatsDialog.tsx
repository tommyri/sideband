import { useId, useLayoutEffect, useRef, useState } from 'react'
import { X } from 'lucide-react'
import { deleteStats } from './api'

export function DeleteStatsDialog({
  profileId,
  name,
  recording,
  synced,
  close,
}: {
  profileId: string
  /** Set when this computer has more than one profile. */
  name?: string
  recording: boolean
  /** Other computers and sync servers have them too. */
  synced: boolean
  close: (deleted: boolean) => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const cancel = useRef<HTMLButtonElement>(null)
  const [busy, setBusy] = useState(false)
  const [failed, setFailed] = useState(false)
  const id = useId()
  useLayoutEffect(() => {
    const element = dialog.current
    element?.showModal()
    cancel.current?.focus()
    return () => element?.close()
  }, [])
  const keep = () => {
    // A failed attempt can have deleted some of it.
    if (!busy) close(failed)
  }
  async function remove() {
    if (busy) return
    setBusy(true)
    setFailed(false)
    try {
      await deleteStats(profileId)
    } catch {
      setBusy(false)
      setFailed(true)
      return
    }
    close(true)
  }
  return (
    <dialog
      ref={dialog}
      className="stats-delete-dialog"
      aria-labelledby={id}
      aria-describedby={`${id}-text ${id}-detail`}
      onCancel={(event) => {
        event.preventDefault()
        event.stopPropagation()
        keep()
      }}
    >
      <header>
        <h2 id={id}>Delete {name ? `${name}’s` : 'your'} stats?</h2>
        <button type="button" aria-label="Close" aria-disabled={busy} onClick={keep}>
          <X size={20} aria-hidden="true" />
        </button>
      </header>
      <p id={id + '-text'}>
        This deletes everything Sideband has recorded about your time in voice, screen sharing and
        messages. The messages themselves stay.
      </p>
      <p id={id + '-detail'} className="stats-delete-detail">
        {synced && 'Your other computers and sync servers delete theirs when they’re next online. '}
        You can’t undo this.{' '}
        {recording ? 'Recording stays on and starts again from zero.' : 'Recording stays off.'}{' '}
        Backups you’ve saved keep their copy.
      </p>
      {failed && (
        <p role="alert" className="stats-delete-detail">
          Couldn’t delete your stats. Some may be left. Try again.
        </p>
      )}
      <div>
        <button
          ref={cancel}
          type="button"
          className="button secondary"
          aria-disabled={busy}
          onClick={keep}
        >
          Cancel
        </button>
        <button
          type="button"
          className="button primary"
          aria-disabled={busy}
          onClick={() => void remove()}
        >
          {failed ? 'Try again' : 'Delete my stats'}
        </button>
      </div>
    </dialog>
  )
}
