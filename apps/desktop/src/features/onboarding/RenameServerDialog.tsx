import { useLayoutEffect, useRef, useState, type FormEvent } from 'react'
import { X } from 'lucide-react'
import type { ServerSummary } from '../../lib/bindings'
import { renameServer } from '../../lib/api'
import { errorText } from '../../lib/errors'
import { refreshServers } from '../../store/app-store'
import './rename-server.css'

const LIMIT = 64

/** Give a saved server the member's own name. An empty name uses the server's. */
export function RenameServerDialog({
  server,
  localOnly = !!server.deviceName,
  close,
}: {
  server: ServerSummary
  localOnly?: boolean
  close: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const savedName = localOnly ? server.deviceName : server.localName
  const [name, setName] = useState(savedName ?? '')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  useLayoutEffect(() => {
    const modal = dialog.current!
    const opener = document.activeElement
    modal.showModal()
    input.current?.select()
    return () => {
      modal.close()
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus()
    }
  }, [])

  async function save(value: string | null) {
    if (busy) return
    if (value === (savedName ?? null)) {
      close()
      return
    }
    setBusy(true)
    setError('')
    try {
      await renameServer(server.id, value, localOnly)
      await refreshServers()
      close()
    } catch (cause) {
      if (dialog.current?.open) {
        setError(errorText(cause))
        setBusy(false)
      }
    }
  }

  function submit(event: FormEvent) {
    event.preventDefault()
    const trimmed = name.trim().normalize('NFC')
    void save(trimmed || null)
  }

  return (
    <dialog
      ref={dialog}
      className="rename-server-dialog"
      aria-labelledby="rename-server-title"
      aria-describedby="rename-server-help"
      onCancel={(event) => {
        event.preventDefault()
        if (!busy) close()
      }}
    >
      <form onSubmit={submit} aria-busy={busy}>
        <header>
          <div>
            <h2 id="rename-server-title">
              {localOnly ? 'Rename on this computer' : 'Rename server'}
            </h2>
            <p>
              {server.label} · {server.host}:{server.port}
            </p>
          </div>
          <button
            type="button"
            className="join-close"
            aria-label="Close"
            disabled={busy}
            onClick={close}
          >
            <X size={18} />
          </button>
        </header>
        <div className="rename-server-fields">
          <label htmlFor="rename-server-name">Name</label>
          <input
            ref={input}
            id="rename-server-name"
            autoComplete="off"
            maxLength={LIMIT}
            placeholder={localOnly ? (server.localName ?? server.label) : server.label}
            value={name}
            disabled={busy}
            aria-describedby={error ? 'rename-server-help rename-server-error' : undefined}
            onChange={(event) => {
              setName(event.target.value)
              setError('')
            }}
          />
          <p id="rename-server-help">
            {localOnly
              ? 'Only you see this name on this computer.'
              : server.nameSyncs
                ? 'Only you see this name. It syncs to your paired devices.'
                : 'Only you see this name. It stays on this computer because you sign in to this server with a password.'}
          </p>
          {error && (
            <p id="rename-server-error" role="alert">
              {error}
            </p>
          )}
        </div>
        <footer>
          {savedName && (
            <button
              type="button"
              className="button secondary rename-server-reset"
              disabled={busy}
              onClick={() => void save(null)}
            >
              {localOnly && server.localName ? 'Use ' + server.localName : 'Use server name'}
            </button>
          )}
          <button type="button" className="button secondary" disabled={busy} onClick={close}>
            Cancel
          </button>
          <button type="submit" className="button primary" disabled={busy}>
            {busy ? 'Saving…' : 'Save'}
          </button>
        </footer>
      </form>
    </dialog>
  )
}
