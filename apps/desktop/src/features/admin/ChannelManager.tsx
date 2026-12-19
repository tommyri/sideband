import { useCallback, useEffect, useRef, useState } from 'react'
import type { ChannelAdminSnapshot } from '../../lib/generated/ChannelAdminSnapshot'
import type { ChannelAdminAction } from '../../lib/generated/ChannelAdminAction'
import type { ServerView } from '../../lib/generated/ServerView'
import { errorText, onChatEvent } from '../chat/api'
import { refreshVoice } from '../voice/store'
import { channelAction, channelSnapshot } from './channels'
import { ChannelEditor } from './ChannelEditor'
import { ChannelMove } from './ChannelMove'
import { ChannelManagerTable, type ChannelChoice, type ChannelDrag } from './ChannelManagerTable'
import './admin.css'
import './channel-manager.css'
type Props = { server: string; view: ServerView; connected: boolean; close: () => void }
type Mode = { kind: 'create'; category: boolean } | ChannelChoice

function successNotice(action: ChannelAdminAction, data: ChannelAdminSnapshot | null) {
  if (action.kind === 'delete') return 'Channel deleted.'
  if (action.kind === 'create')
    return action.channelKind === 1 ? 'Category created.' : 'Channel created.'
  if (action.kind === 'move') {
    const moved = data?.channels.find((c) => c.id === action.channel)
    return moved?.kind === 1 ? 'Category moved.' : 'Channel moved.'
  }
  return 'Channel settings saved.'
}

export function ChannelManager(props: Props) {
  return (
    <ChannelPanel
      key={`${props.server}:${props.view.ownUserId}:${props.connected}:${props.view.canManageChannels}`}
      {...props}
    />
  )
}
function ChannelPanel({ server, view, connected, close }: Props) {
  const dialog = useRef<HTMLDialogElement>(null)
  const alive = useRef(false)
  const generation = useRef(0)
  const [data, setData] = useState<ChannelAdminSnapshot | null>(null)
  const [loading, setLoading] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const [mode, setMode] = useState<Mode | null>(null)
  const [confirmation, setConfirmation] = useState('')
  const [drag, setDrag] = useState<ChannelDrag | null>(null)
  const permitted = connected && view.canManageChannels
  const load = useCallback(async () => {
    if (!permitted) return
    const revision = ++generation.current
    setDrag(null)
    setLoading(true)
    try {
      const next = await channelSnapshot(server)
      if (alive.current && revision === generation.current) setData(next)
    } catch (e) {
      if (alive.current && revision === generation.current) {
        setData(null)
        setError(errorText(e))
      }
    } finally {
      if (alive.current && revision === generation.current) setLoading(false)
    }
  }, [server, permitted])
  useEffect(() => {
    alive.current = true
    const previous = document.activeElement as HTMLElement | null
    const element = dialog.current
    element?.showModal()
    return () => {
      alive.current = false
      element?.close()
      previous?.focus()
    }
  }, [])
  useEffect(() => {
    const requests = generation
    // Synchronize the administration view with server snapshots and live channel changes.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    void load()
    const stop = onChatEvent(({ serverId, event }) => {
      if (
        serverId === server &&
        ['channelsChanged', 'resynced', 'rolesChanged', 'membersChanged'].includes(event.kind)
      )
        void load()
    })
    return () => {
      requests.current++
      stop()
    }
  }, [load, server])
  const mutate = async (action: ChannelAdminAction) => {
    if (!permitted || busy) return
    setBusy(true)
    setError('')
    setNotice('')
    try {
      await channelAction(server, action)
      if (!alive.current) return
      setMode(null)
      setConfirmation('')
      setNotice(successNotice(action, data))
      await refreshVoice(server)
      if (alive.current) await load()
    } catch (e) {
      if (alive.current) {
        setError(
          `${errorText(e)} If the connection was interrupted, refresh the list before retrying.`,
        )
        if (action.kind === 'move') await load()
      }
    } finally {
      if (alive.current) setBusy(false)
    }
  }
  const choose = (next: Mode) => {
    setMode(next)
    setConfirmation('')
    setError('')
    setNotice('')
  }
  const disabled = !permitted || busy || loading || !!mode || !!drag
  const status = drag
    ? drag.drop
      ? `Move ${drag.source.name} ${drag.drop.edge} ${drag.drop.target.name}  ·  Esc to cancel`
      : `Move ${drag.source.name}  ·  Esc to cancel`
    : notice
  return (
    <dialog
      ref={dialog}
      className="admin-dialog channel-manager"
      aria-labelledby="channels-admin-title"
      onKeyDown={(e) => {
        if (drag && e.key === 'Escape') {
          e.preventDefault()
          setDrag(null)
        }
      }}
      onCancel={(e) => {
        e.preventDefault()
        if (!busy) {
          if (drag) setDrag(null)
          else if (mode) setMode(null)
          else close()
        }
      }}
    >
      <header>
        <h2 id="channels-admin-title">Manage channels</h2>
        <button className="button secondary" disabled={busy} onClick={close}>
          Close
        </button>
      </header>
      <p className="channel-manager-status" role="status" data-active={!!status}>
        {status ||
          (mode
            ? 'Only channels visible to your account are listed.'
            : 'Drag a handle or choose Move. Only channels you can see are listed.')}
      </p>
      {!connected && <p role="status">Reconnect to manage channels.</p>}
      {!view.canManageChannels && <p role="alert">Manage channels permission is required.</p>}
      {error && <p role="alert">{error}</p>}
      <div className="channel-tools">
        <button
          className="button primary"
          disabled={disabled || !data}
          onClick={() => choose({ kind: 'create', category: false })}
        >
          New channel
        </button>
        <button
          className="button secondary"
          disabled={disabled || !data}
          onClick={() => choose({ kind: 'create', category: true })}
        >
          New category
        </button>
        <button
          className="button secondary"
          disabled={disabled}
          onClick={() => {
            setError('')
            void load()
          }}
        >
          Refresh
        </button>
      </div>
      {loading && !data && <p role="status">Loading channels…</p>}
      {data && permitted && (
        <>
          {mode?.kind === 'create' && (
            <ChannelEditor
              key="create"
              category={mode.category}
              original={null}
              snapshot={data}
              busy={busy}
              save={mutate}
              cancel={() => setMode(null)}
            />
          )}
          {mode?.kind === 'edit' && (
            <ChannelEditor
              key={`edit:${mode.channel.id}`}
              original={mode.channel}
              snapshot={data}
              busy={busy}
              save={mutate}
              cancel={() => setMode(null)}
            />
          )}
          {mode?.kind === 'move' && (
            <ChannelMove
              key={`move:${mode.channel.id}`}
              channel={mode.channel}
              channels={data.channels}
              busy={busy}
              save={mutate}
              cancel={() => setMode(null)}
            />
          )}
          {mode?.kind === 'delete' && (
            <section
              className="invite-confirm"
              role="alertdialog"
              aria-labelledby="delete-channel-title"
            >
              <h3 id="delete-channel-title">Delete {mode.channel.name}?</h3>
              <p>
                {mode.channel.kind === 1
                  ? 'This deletes the category and every channel inside it, including channels hidden from you. '
                  : ''}
                Messages will no longer be accessible and anyone in affected voice channels will be
                disconnected. This cannot be undone in the app.
              </p>
              <label className="channel-delete-label">
                Type {mode.channel.name} to confirm
                <input
                  autoFocus
                  value={confirmation}
                  onChange={(e) => setConfirmation(e.target.value)}
                  disabled={busy}
                />
              </label>
              <button
                className="button primary"
                disabled={
                  busy ||
                  confirmation !== mode.channel.name ||
                  !data.channels.some((c) => c.id === mode.channel.id)
                }
                onClick={() => void mutate({ kind: 'delete', channel: mode.channel.id })}
              >
                Confirm delete
              </button>
              <button className="button secondary" disabled={busy} onClick={() => setMode(null)}>
                Cancel
              </button>
            </section>
          )}
          {(!mode || mode.kind === 'delete') && (
            <ChannelManagerTable
              channels={data.channels}
              disabled={busy || loading || !!mode}
              drag={drag}
              setDrag={setDrag}
              choose={choose}
              move={mutate}
            />
          )}
          {!mode && !loading && data.channels.length === 0 && (
            <p>No channels to display. Create a category, text or voice channel to get started.</p>
          )}
        </>
      )}
    </dialog>
  )
}
