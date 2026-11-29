import { Hash, Volume2 } from 'lucide-react'
import { useLayoutEffect, useRef, useState, type FormEvent } from 'react'
import { createChannel } from '../../lib/api'
import { errorText } from '../../lib/errors'
import './create-channel.css'

const channelTypes = [
  { value: 2, label: 'Text', Icon: Hash },
  { value: 3, label: 'Voice', Icon: Volume2 },
] as const

interface Props {
  server: string
  parentId: string | null
  supportsPrivateRooms?: boolean
  location: string
  unavailable: string
  close: () => void
  complete: (id: string) => void
}

export function CreateChannelDialog({
  server,
  parentId,
  supportsPrivateRooms,
  location,
  unavailable,
  close,
  complete,
}: Props) {
  const dialog = useRef<HTMLDialogElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const submitting = useRef(false)
  const [busy, setBusy] = useState(false)
  const [name, setName] = useState('')
  const [inviteOnly, setInviteOnly] = useState(false)
  const [kind, setKind] = useState(2)
  const [error, setError] = useState('')
  const [invalidName, setInvalidName] = useState(false)

  useLayoutEffect(() => {
    const modal = dialog.current!
    modal.showModal()
    input.current?.focus()
    return () => modal.close()
  }, [])

  function dismiss() {
    if (submitting.current) return
    dialog.current?.close()
    close()
  }

  async function submit(event: FormEvent) {
    event.preventDefault()
    if (submitting.current || unavailable) return
    const trimmed = name.trim().normalize('NFC')
    if (!trimmed || [...trimmed].length > 64) {
      setInvalidName(true)
      setError('Enter a name between 1 and 64 characters.')
      input.current?.focus()
      return
    }
    submitting.current = true
    setBusy(true)
    setError('')
    try {
      // The server clamps the requested position to the end of this sibling list.
      const id = await createChannel({
        serverId: server,
        parentId,
        ...(inviteOnly ? { inviteOnly: true } : {}),
        name: trimmed,
        kind,
        topic: null,
        position: 2_147_483_647,
      })
      if (dialog.current?.open) complete(id)
    } catch (cause) {
      if (dialog.current?.open) setError(errorText(cause))
    } finally {
      submitting.current = false
      if (dialog.current?.open) setBusy(false)
    }
  }

  return (
    <dialog
      ref={dialog}
      className="create-channel-dialog"
      aria-labelledby="create-channel-title"
      aria-describedby="create-channel-location"
      onCancel={(event) => {
        event.preventDefault()
        dismiss()
      }}
    >
      <form onSubmit={submit} aria-busy={busy}>
        <header>
          <h2 id="create-channel-title">Create channel</h2>
          <p id="create-channel-location">In {location}</p>
        </header>
        <div className="create-channel-fields">
          <label htmlFor="create-channel-name">Name</label>
          <input
            ref={input}
            id="create-channel-name"
            autoComplete="off"
            value={name}
            disabled={busy}
            aria-invalid={invalidName || undefined}
            aria-describedby={error || unavailable ? 'create-channel-error' : undefined}
            onChange={(event) => {
              setName(event.target.value)
              setInvalidName(false)
              setError('')
            }}
          />
          {(unavailable || error) && (
            <p id="create-channel-error" role="alert">
              {unavailable || error}
            </p>
          )}
          <fieldset disabled={busy}>
            <legend>Type</legend>
            <div className="create-channel-types">
              {channelTypes.map(({ value, label, Icon }) => (
                <label key={value}>
                  <input
                    type="radio"
                    name="channel-type"
                    value={value}
                    checked={kind === value}
                    onChange={() => setKind(value)}
                  />
                  <Icon size={18} aria-hidden="true" />
                  {label}
                </label>
              ))}
            </div>
          </fieldset>
          {supportsPrivateRooms && (
            <fieldset disabled={busy}>
              <legend>Access</legend>
              <div className="create-channel-types create-channel-access">
                {['Open', 'Invite only'].map((label, index) => (
                  <label key={label}>
                    <input
                      type="radio"
                      name="channel-access"
                      checked={inviteOnly === (index === 1)}
                      onChange={() => setInviteOnly(index === 1)}
                    />
                    {label}
                  </label>
                ))}
              </div>
            </fieldset>
          )}
        </div>
        <footer>
          <button type="button" className="button secondary" disabled={busy} onClick={dismiss}>
            Cancel
          </button>
          <button type="submit" className="button primary" disabled={busy || !!unavailable}>
            {busy ? 'Creating…' : 'Create'}
          </button>
        </footer>
      </form>
    </dialog>
  )
}
