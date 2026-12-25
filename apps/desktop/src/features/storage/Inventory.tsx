import { memo, useLayoutEffect, useRef, useState } from 'react'
import {
  formatBytes,
  formatPeriod,
  uploadBreakdown,
  uploadFiles,
  type Group,
  type Sort,
  type StorageProps,
  type UploadFile,
} from './api'
import { Cleanup, type Proposal } from './Cleanup'
import { useUploadPages } from './useUploadPages'
import './inventory.css'

type Props = StorageProps & { tab: 'overview' | 'files' }
type ChannelName = (id: string, name: string) => string
const fileCount = (count: number) => `${count} ${count === 1 ? 'file' : 'files'}`
const selectionLimit = 1000

export function Inventory(props: Props) {
  const { connected, waiting, serverId, channelKinds, overview, selectTab, tab } = props
  const { usage, policy } = overview
  const [group, setGroup] = useState<Group>('channel')
  const [sort, setSort] = useState<Sort>('largest')
  const [selection, setSelection] = useState(new Map<string, UploadFile>())
  const [byRule, setByRule] = useState(false)
  const [revision, setRevision] = useState(0)
  const channelName: ChannelName = (id, name) => (channelKinds.get(id) === 2 ? `#${name}` : name)
  const visibleFiles = usage.files - usage.privateFiles
  const version = `${serverId}:${policy.revision}:${visibleFiles}:${usage.bytes}:${revision}`

  function openFiles(rule: boolean) {
    setByRule(rule)
    selectTab('files')
  }

  function toggle(file: UploadFile) {
    setSelection((prev) => {
      const next = new Map(prev)
      if (next.has(file.id)) next.delete(file.id)
      else if (next.size < selectionLimit) next.set(file.id, file)
      return next
    })
  }

  function selected(): Proposal | null {
    const first = selection.values().next().value
    if (!first) return null
    return {
      rule: { kind: 'selection', ids: [...selection.keys()] },
      description:
        selection.size === 1
          ? `${first.filename}  ·  ${channelName(first.channelId, first.channelName)}`
          : 'Selected files in channels you can view',
    }
  }

  if (tab === 'overview')
    return (
      <>
        <div className="storage-content inventory-overview">
          <div className="inventory-summary">
            <div>
              <h3>{formatBytes(usage.storedBytes)} on disk</h3>
              <p>
                {usage.files
                  ? `${usage.files} ${usage.files === 1 ? 'upload' : 'uploads'}  ·  ${formatBytes(usage.bytes)}`
                  : 'No uploads yet'}
              </p>
              <p>Identical files share space on disk.</p>
            </div>
            <div className="inventory-choices">
              <button
                className="storage-choice"
                aria-pressed={group === 'channel'}
                disabled={!connected}
                onClick={() => setGroup('channel')}
              >
                Channels
              </button>
              <button
                className="storage-choice"
                aria-pressed={group === 'member'}
                disabled={!connected}
                onClick={() => setGroup('member')}
              >
                Members
              </button>
            </div>
          </div>
          {usage.files ? (
            <>
              <Breakdown
                key={`${version}:${group}`}
                serverId={serverId}
                group={group}
                connected={connected}
                channelName={channelName}
                bytes={usage.bytes - usage.privateBytes}
              />
              <div className="inventory-private">
                <div className="inventory-bucket">
                  <strong>Private uploads</strong>
                  <span>{fileCount(usage.privateFiles)}</span>
                  <strong>{formatBytes(usage.privateBytes)}</strong>
                </div>
                <p>DMs and channels you can’t view are counted together. Details stay private.</p>
              </div>
            </>
          ) : (
            <div className="inventory-empty">
              <h3>No files to clean up</h3>
              <p>Files shared in conversations will appear here.</p>
            </div>
          )}
        </div>
        <footer className="storage-footer">
          <span className="inventory-start">Retention · {formatPeriod(policy.period)}</span>
          <button
            className="storage-button inventory-view"
            disabled={!connected || !visibleFiles}
            onClick={() => openFiles(false)}
          >
            View files
          </button>
          <button
            className="storage-button inventory-clean"
            disabled={!connected || !usage.files}
            onClick={() => openFiles(true)}
          >
            Clean up by rule
          </button>
        </footer>
      </>
    )

  return (
    <Cleanup
      {...props}
      byRule={byRule}
      sort={sort}
      channelName={channelName}
      selected={selected()}
      selectedCount={selection.size}
      editRule={setByRule}
      reset={() => {
        setByRule(false)
        setSelection(new Map())
        setRevision((value) => value + 1)
      }}
    >
      <div className="inventory-sort">
        <div className="inventory-choices">
          <button
            className="storage-choice"
            aria-pressed={sort === 'largest'}
            disabled={!connected}
            onClick={() => setSort('largest')}
          >
            Largest
          </button>
          <button
            className="storage-choice"
            aria-pressed={sort === 'oldest'}
            disabled={!connected}
            onClick={() => setSort('oldest')}
          >
            Oldest
          </button>
        </div>
        <span>Only channels you can view</span>
      </div>
      <Files
        key={`${version}:${sort}`}
        serverId={serverId}
        sort={sort}
        channelName={channelName}
        total={visibleFiles}
        selection={selection}
        toggle={toggle}
        connected={connected}
        paused={!connected || waiting}
      />
    </Cleanup>
  )
}

function Breakdown({
  serverId,
  group,
  bytes,
  connected,
  channelName,
}: {
  serverId: string
  group: Group
  bytes: number
  connected: boolean
  channelName: ChannelName
}) {
  const { rows, error, onScroll } = useUploadPages(
    uploadBreakdown,
    serverId,
    group,
    false,
    connected,
  )
  return (
    <div
      className="inventory-breakdown"
      tabIndex={0}
      role="region"
      aria-label={group === 'channel' ? 'Channel usage' : 'Member usage'}
      onScroll={(e) => onScroll(e.currentTarget)}
    >
      {rows.map((row) => {
        const label = group === 'channel' ? channelName(row.id, row.name) : row.name
        return (
          <div className="inventory-bucket" key={row.id}>
            <strong title={label}>{label}</strong>
            <div className="inventory-track">
              <div style={{ width: `${bytes ? Math.min(100, (100 * row.bytes) / bytes) : 0}%` }} />
            </div>
            <span>{fileCount(row.files)}</span>
            <strong>{formatBytes(row.bytes)}</strong>
          </div>
        )
      })}
      {error && <p role="alert">{error}</p>}
    </div>
  )
}

const shortDate = new Intl.DateTimeFormat('en-GB', {
  day: 'numeric',
  month: 'short',
  timeZone: 'UTC',
})
const gap = 5
const rowHeight = 54 + gap

type RowProps = {
  channelName: ChannelName
  selection: Map<string, UploadFile>
  toggle: (file: UploadFile) => void
  paused: boolean
}

function Files({
  serverId,
  sort,
  total,
  connected,
  ...props
}: RowProps & {
  serverId: string
  sort: Sort
  total: number
  connected: boolean
}) {
  const { rows, error, onScroll } = useUploadPages(uploadFiles, serverId, sort, false, connected)
  const container = useRef<HTMLDivElement>(null)
  const [height, setHeight] = useState(0)
  const [top, setTop] = useState(0)
  useLayoutEffect(() => {
    const list = container.current
    if (!list || typeof ResizeObserver === 'undefined') return
    setHeight(list.clientHeight)
    const observer = new ResizeObserver(() => setHeight(list.clientHeight))
    observer.observe(list)
    return () => observer.disconnect()
  }, [])
  // Partial rows count once their centre is visible, excluding the gap.
  const first = Math.round((top + gap / 2) / rowHeight) + 1
  const last = Math.min(rows.length, Math.round((top + height + gap / 2) / rowHeight))
  return (
    <>
      <div
        className="inventory-files"
        ref={container}
        role="group"
        aria-label="Uploads"
        onScroll={(e) => {
          setTop(Math.max(0, e.currentTarget.scrollTop))
          onScroll(e.currentTarget)
        }}
      >
        <FileRows rows={rows} {...props} />
        {error && <p role="alert">{error}</p>}
      </div>
      <div className="inventory-range">
        <span>{last ? `${first}–${last} of ${fileCount(total)}` : fileCount(total)}</span>
        {last < total && <span>Scroll for more</span>}
      </div>
    </>
  )
}

// Scrolling updates the range indicator without rebuilding the loaded rows.
const FileRows = memo(function FileRows({
  rows,
  channelName,
  selection,
  toggle,
  paused,
}: RowProps & { rows: UploadFile[] }) {
  return rows.map((file) => {
    const checked = selection.has(file.id)
    const attribution = `${channelName(file.channelId, file.channelName)}  ·  ${file.memberName}`
    return (
      <label key={file.id} className="inventory-file">
        <input
          className="inventory-check"
          type="checkbox"
          checked={checked}
          disabled={paused || (!checked && selection.size >= selectionLimit)}
          onChange={() => toggle(file)}
        />
        <span className="inventory-meta">
          <strong title={file.filename}>{file.filename}</strong>
          <span title={attribution}>{attribution}</span>
        </span>
        <time dateTime={new Date(file.createdAtMs).toISOString()}>
          {shortDate.format(file.createdAtMs)}
        </time>
        <strong>{formatBytes(file.size)}</strong>
      </label>
    )
  })
})
