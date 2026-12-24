import { AdminSurface } from '../settings/AdminSurface'
import { useCallback, useEffect, useRef, useState } from 'react'
import type { ChannelAdminSnapshot } from '../../lib/generated/ChannelAdminSnapshot'
import type { ChannelAdminAction } from '../../lib/generated/ChannelAdminAction'
import type { ServerView } from '../../lib/generated/ServerView'
import { errorText } from '../chat/api'
import { refreshVoice } from '../voice/store'
import {
  channelAction,
  channelChanged,
  channelMoved,
  channelOutcome,
  channelSnapshot,
} from './channels'
import { ChannelEditor } from './ChannelEditor'
import { ChannelMove } from './ChannelMove'
import { ChannelManagerTable, type ChannelChoice, type ChannelDrag } from './ChannelManagerTable'
import { accessDenied, useAdminChanges } from './useAdminChanges'
import { interrupted, interruption, useOutcome, useRetry, useWaiting, useWrite } from './useWrite'
import './admin.css'
import './channel-manager.css'
type Props = { server: string; view: ServerView; connected: boolean; close: () => void }
type Change = { action: ChannelAdminAction; before: ChannelAdminSnapshot }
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

// Follow the dragged channel into a new snapshot. The next dragover works out
// the drop again from the current list.
function continueDrag(drag: ChannelDrag | null, { channels }: ChannelAdminSnapshot) {
  const source = channels.find((c) => c.id === drag?.source.id)
  return source ? { source, drop: null } : null
}

export function ChannelManager(props: Props) {
  return (
    <ChannelPanel
      key={`${props.server}:${props.view.ownUserId}:${props.view.canManageChannels}`}
      {...props}
    />
  )
}
function ChannelPanel({ server, view, connected, close }: Props) {
  const alive = useRef(false)
  const generation = useRef(0)
  const [data, setData] = useState<ChannelAdminSnapshot | null>(null)
  const [loading, setLoading] = useState(false)
  const { send, saving: busy, lost, settle } = useWrite<Change>(connected)
  const { waiting, failures, checked, failed, recheck } = useWaiting(connected)
  const [error, setError] = useState('')
  const [loadError, setLoadError] = useState('')
  const [notice, setNotice] = useState('')
  const [mode, setMode] = useState<Mode | null>(null)
  const [confirmation, setConfirmation] = useState('')
  const [drag, setDrag] = useState<ChannelDrag | null>(null)
  if (!connected && drag) setDrag(null)
  const permitted = view.canManageChannels
  const paused = !connected || waiting || !!lost
  // A background read leaves the table, a drag and an open editor usable. Only
  // losing access removes them; ChannelEditor reports a real conflict itself.
  const load = useCallback(
    async (background = false) => {
      if (!permitted || !connected) return
      const revision = ++generation.current
      if (!background) setLoading(true)
      try {
        const next = await channelSnapshot(server)
        if (!alive.current || revision !== generation.current) return
        setData(next)
        setDrag((drag) => continueDrag(drag, next))
        setLoadError('')
        checked()
      } catch (e) {
        if (!alive.current || revision !== generation.current) return
        if (accessDenied(e)) {
          setData(null)
          setMode(null)
          setDrag(null)
        } else failed()
        setLoadError(errorText(e))
      } finally {
        if (alive.current && revision === generation.current) setLoading(false)
      }
    },
    [server, permitted, connected, checked, failed],
  )
  useEffect(() => {
    alive.current = true
    return () => {
      alive.current = false
    }
  }, [])
  useEffect(() => {
    const requests = generation
    // Read the current channels on mount and when the section is shown again.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    void load()
    return () => {
      requests.current++
    }
  }, [load])
  useRetry(failures, () => void load(true))
  useAdminChanges(server, () => void load(true), { kinds: ['channelsChanged'] })
  const mutate = async (action: ChannelAdminAction) => {
    if (!permitted || busy || paused || !data) return
    setError('')
    setNotice('')
    try {
      const reply = await send({ action, before: data }, () => channelAction(server, action))
      if (!alive.current) return
      if (!reply) {
        recheck()
        void load(true)
        return
      }
      setMode(null)
      setConfirmation('')
      setNotice(successNotice(action, data))
      await refreshVoice(server)
      if (alive.current) await load()
    } catch (e) {
      if (alive.current) {
        setError(errorText(e))
        if (action.kind === 'move') await load()
      }
    }
  }
  useOutcome(lost, connected && !waiting && !!data, ({ action, before }) => {
    settle()
    if (!channelOutcome(action, before, data!))
      return setError(mode && action.kind !== 'delete' ? interrupted.failed : interrupted.refused)
    setMode(null)
    setConfirmation('')
    setNotice(successNotice(action, before))
    void refreshVoice(server)
  })
  const choose = (next: Mode) => {
    setMode(next)
    setConfirmation('')
    setError('')
    setNotice('')
  }
  const disabled = !permitted || paused || busy || loading || !!mode || !!drag
  const status = drag
    ? drag.drop
      ? `Move ${drag.source.name} ${drag.drop.edge} ${drag.drop.target.name}  ·  Esc to cancel`
      : `Move ${drag.source.name}  ·  Esc to cancel`
    : notice
  return (
    <AdminSurface
      title="Manage channels"
      className="admin-dialog channel-manager"
      close={close}
      busy={busy}
      dirty={!!mode}
      waiting={paused}
      told={
        !!error ||
        !!loadError ||
        !!notice ||
        (!!data &&
          !!mode &&
          mode.kind !== 'create' &&
          (mode.kind === 'edit'
            ? channelChanged(mode.channel, data)
            : !data.channels.some((c) => c.id === mode.channel.id) ||
              (mode.kind === 'move' &&
                !busy &&
                !paused &&
                channelMoved(mode.channel, data.channels))))
      }
      onEscape={drag ? () => setDrag(null) : undefined}
    >
      <p className="channel-manager-status" role="status" data-active={!!status}>
        {status ||
          (mode
            ? 'Only channels visible to your account are listed.'
            : 'Drag a handle or choose Move. Only channels you can see are listed.')}
      </p>
      {!view.canManageChannels && <p role="alert">Manage channels permission is required.</p>}
      {(lost || error || (connected && loadError)) && (
        <p role="alert">{lost ? interruption(connected) : error || loadError}</p>
      )}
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
          disabled={!permitted || !connected || busy || loading || !!mode || !!drag}
          onClick={() => {
            setError('')
            void load()
          }}
        >
          Refresh
        </button>
      </div>
      {connected && loading && !data && <p role="status">Loading channels…</p>}
      {data && permitted && (
        <>
          {mode?.kind === 'create' && (
            <ChannelEditor
              key="create"
              category={mode.category}
              original={null}
              snapshot={data}
              busy={busy}
              paused={paused}
              connected={connected}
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
              paused={paused}
              connected={connected}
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
              paused={paused}
              connected={connected}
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
                  readOnly={paused}
                  onChange={(e) => setConfirmation(e.target.value)}
                  disabled={busy}
                />
              </label>
              <button
                className="button primary"
                disabled={
                  busy ||
                  paused ||
                  confirmation !== mode.channel.name ||
                  !data.channels.some((c) => c.id === mode.channel.id)
                }
                onClick={() => void mutate({ kind: 'delete', channel: mode.channel.id })}
              >
                Confirm delete
              </button>
              <button
                className="button secondary"
                disabled={busy || !connected}
                onClick={() => setMode(null)}
              >
                Cancel
              </button>
            </section>
          )}
          {(!mode || mode.kind === 'delete') && (
            <ChannelManagerTable
              channels={data.channels}
              disabled={busy || paused || loading || !!mode}
              drag={drag}
              setDrag={setDrag}
              choose={choose}
              move={mutate}
            />
          )}
          {!mode && connected && !loading && data.channels.length === 0 && (
            <p>No channels to display. Create a category, text or voice channel to get started.</p>
          )}
        </>
      )}
    </AdminSurface>
  )
}
