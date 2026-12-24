import { AdminSection } from '../settings/adminSection'
import { useRetry, useWaiting } from '../admin/useWrite'
import { X } from 'lucide-react'
import {
  useContext,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from 'react'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import type { ServerView } from '../../lib/generated/ServerView'
import { serverName } from '../../lib/serverName'
import { errorText, onChatEvent } from '../chat/api'
import { getUploadStorage, type Confirmation, type Overview, type StorageTab } from './api'
import { ImpactReview } from './ImpactReview'
import { Inventory } from './Inventory'
import { Retention } from './Retention'
import './storage.css'

const tabs = ['overview', 'files', 'retention'] as const
type Props = {
  server: ServerSummary
  view: ServerView
  connected?: boolean
  initial?: Overview
  close: () => void
}

export function StorageDialog({ server, view, connected = true, initial, close }: Props) {
  const embedded = !!useContext(AdminSection)
  const id = useId()
  const dialog = useRef<HTMLDialogElement>(null)
  const request = useRef(0)
  const [overview, setOverview] = useState(initial)
  const { waiting, failures, checked, failed, recheck } = useWaiting(connected)
  const [notice, setNotice] = useState('')
  const [error, setError] = useState('')
  const [tab, setTab] = useState<StorageTab>(initial ? 'retention' : 'overview')
  const [inventory, setInventory] = useState<'overview' | 'files' | null>(
    initial ? null : 'overview',
  )
  const [review, setReview] = useState<Confirmation>()
  const resolve = useRef<((ok: boolean) => void) | null>(null)
  const channelKinds = useMemo(
    () => new Map(view.channels.map(({ id, kind }) => [id, kind])),
    [view.channels],
  )
  const scope = useMemo(() => [...channelKinds.keys()].sort().join(','), [channelKinds])
  const hasInitialSnapshot = useRef(!!initial)
  const refresh = useCallback(
    async (background = false) => {
      const sequence = ++request.current
      try {
        const next = await getUploadStorage(server.id)
        if (sequence === request.current) {
          setOverview(next)
          setError('')
          checked()
        }
        return next
      } catch (err) {
        if (sequence === request.current) {
          if (background) setError(errorText(err))
          failed()
        }
        throw err
      }
    },
    [server.id, checked, failed],
  )
  useRetry(failures, () => void refresh(true).catch(() => {})) // Already shown in the panel.

  useLayoutEffect(() => {
    if (embedded) return
    const element = dialog.current!
    const opener = document.activeElement
    element.showModal()
    element.querySelector<HTMLElement>('[aria-selected=true]')?.focus()
    return () => {
      element.close()
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus({ preventScroll: true })
    }
  }, [embedded])

  // When channel access changes, discard the previous rows and any review
  // naming a file in them. Keep the unsaved retention draft.
  useLayoutEffect(() => () => resolve.current?.(false), [scope])

  // Nothing can be confirmed without the server.
  useLayoutEffect(() => {
    if (!connected) resolve.current?.(false)
  }, [connected])

  useEffect(() => {
    if (!connected) return
    const reload = () => void refresh(true).catch(() => {}) // Already shown in the panel.
    if (!hasInitialSnapshot.current) reload()
    hasInitialSnapshot.current = false
    return onChatEvent(({ serverId, event }) => {
      if (serverId !== server.id) return
      if (event.kind === 'uploadPeriodChanged' || event.kind === 'resynced') reload()
    })
  }, [refresh, scope, server.id, connected])

  const confirmReview = (options: Confirmation) =>
    new Promise<boolean>((answer) => {
      if ((!embedded && !dialog.current?.open) || resolve.current) return answer(false)
      resolve.current = (approved) => {
        resolve.current = null
        setReview(undefined)
        answer(approved)
      }
      setReview(options)
    })
  const selectTab = (next: StorageTab) => {
    setNotice('')
    setTab(next)
    if (next !== 'retention') setInventory(next)
    document.getElementById(id + next)?.focus()
  }
  const props = {
    serverId: server.id,
    channelKinds,
    connected,
    waiting,
    recheck: () => {
      recheck()
      void refresh(true).catch(() => {}) // Already shown in the panel.
    },
    refresh,
    setNotice,
    selectTab,
    close,
    confirmReview,
  }
  const body = (
    <>
      <div role="tablist" aria-label="Storage">
        {tabs.map((key, index) => (
          <button
            role="tab"
            id={id + key}
            key={key}
            aria-controls={id + (key === 'retention' ? 'policy' : 'inventory')}
            aria-selected={tab === key}
            tabIndex={tab === key ? 0 : -1}
            onClick={() => selectTab(key)}
            onKeyDown={(event) => {
              const move = {
                ArrowLeft: index + tabs.length - 1,
                ArrowRight: index + 1,
                Home: 0,
                End: 2,
              }
              if (!Object.hasOwn(move, event.key)) return
              event.preventDefault()
              selectTab(tabs[move[event.key as keyof typeof move] % tabs.length]!)
            }}
          >
            {key.charAt(0).toUpperCase() + key.slice(1)}
          </button>
        ))}
      </div>
      {error && connected && (
        <p role="alert" className="storage-error">
          {error}
        </p>
      )}
      {!overview && !error && connected && <p role="status">Loading…</p>}
      <div
        role="tabpanel"
        id={id + 'inventory'}
        aria-labelledby={id + (inventory ?? 'overview')}
        hidden={tab === 'retention'}
      >
        {overview && inventory && (
          <Inventory key={scope} {...props} overview={overview} tab={inventory} />
        )}
      </div>
      <div
        role="tabpanel"
        id={id + 'policy'}
        aria-labelledby={id + 'retention'}
        hidden={tab !== 'retention'}
      >
        {overview && <Retention {...props} overview={overview} />}
      </div>
      {review && <ImpactReview options={review} answer={(ok) => resolve.current?.(ok)} />}
    </>
  )
  if (embedded)
    return (
      <section className="admin-panel storage-panel" aria-label="Storage">
        {notice && (
          <div className="storage-caption">
            <strong role="status">{notice}</strong>
          </div>
        )}
        {body}
      </section>
    )
  return (
    <dialog
      ref={dialog}
      className="storage-panel"
      aria-labelledby={id}
      onCancel={(event) => {
        if (event.currentTarget !== event.target) return
        event.preventDefault()
        close()
      }}
    >
      <header>
        <h2 id={id}>Storage</h2>
        <button type="button" className="icon-button" aria-label="Close Storage" onClick={close}>
          <X size={20} />
        </button>
        <div className="storage-caption">
          <span>{serverName(server)}</span>
          <strong role="status">{notice}</strong>
        </div>
      </header>
      {body}
    </dialog>
  )
}
