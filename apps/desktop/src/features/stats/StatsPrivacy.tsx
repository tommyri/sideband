import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { StatsSettings } from '../../lib/generated/StatsSettings'
import { useAppStore } from '../../store/app-store'
import { friendlyError } from '../onboarding/validation'
import { localProfiles } from '../profile/managementApi'
import { closeSettings, useSettings } from '../settings/navigation'
import { DeleteStatsDialog } from './DeleteStatsDialog'
import { setStatsRecording, statsSettings } from './api'
import './stats.css'

type Row = StatsSettings & { id: string; name: string }

async function load(): Promise<Row[]> {
  const { profiles } = await localProfiles()
  return Promise.all(
    profiles.map(async ({ id, name }) => ({ id, name, ...(await statsSettings(id)) })),
  )
}

/** Settings → Privacy → Your stats. */
export function StatsPrivacy({ focus }: { focus?: boolean }) {
  const [rows, setRows] = useState<Row[]>()
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [deleting, setDeleting] = useState<Row | null>(null)
  const heading = useRef<HTMLHeadingElement>(null)
  const opener = useRef<HTMLButtonElement | null>(null)
  const refresh = useCallback(
    () =>
      load().then(
        (loaded) => {
          setRows(loaded)
          setError('')
        },
        (caught: unknown) => setError(friendlyError(caught)),
      ),
    [],
  )
  useEffect(() => {
    void refresh()
  }, [refresh])
  const loaded = !!rows
  useLayoutEffect(() => {
    if (!focus || !loaded) return
    heading.current?.scrollIntoView?.({ block: 'start' })
    heading.current?.focus({ preventScroll: true })
  }, [focus, loaded])
  // Without a profile there is nothing to record.
  if (rows ? !rows.length : !error) return null
  const several = !!rows && rows.length > 1

  async function record(row: Row, recording: boolean) {
    if (busy) return
    setBusy(true)
    try {
      await setStatsRecording(row.id, recording)
      await refresh()
    } catch (caught) {
      setError(friendlyError(caught))
    } finally {
      setBusy(false)
    }
  }
  const remove = (row: Row) => (
    <button
      type="button"
      className="button secondary"
      aria-label={several ? `Delete stats for ${row.name}` : 'Delete my stats'}
      aria-disabled={row.empty}
      onClick={(event) => {
        if (row.empty) return
        opener.current = event.currentTarget
        setDeleting(row)
      }}
    >
      Delete…
    </button>
  )
  const single = !several && rows?.[0]
  return (
    <section className="stats-privacy" aria-labelledby="your-stats">
      <header>
        <h3 id="your-stats" ref={heading} tabIndex={-1}>
          Your stats
        </h3>
        <button
          type="button"
          className="button secondary"
          onClick={() => {
            closeSettings()
            // Unsaved changes can keep Settings open.
            if (!useSettings.getState().route) useAppStore.getState().openStats()
          }}
        >
          Open your stats
        </button>
      </header>
      {rows?.map((row) => (
        <div key={row.id} className="stats-row">
          <label htmlFor={'record-stats-' + row.id}>
            {several ? `Record stats for ${row.name}` : 'Record my stats'}
          </label>
          {several && remove(row)}
          <input
            id={'record-stats-' + row.id}
            className="settings-switch"
            type="checkbox"
            role="switch"
            aria-describedby="stats-recorded stats-kept"
            checked={row.recording}
            onChange={(event) => void record(row, event.target.checked)}
          />
        </div>
      ))}
      {error && <p role="alert">{error}</p>}
      <p id="stats-recorded">
        Counts your time in voice rooms, who you spent it with, how much you talked, the screens you
        shared or watched, and your messages and reactions. Never keeps what anyone says, writes or
        shows.
      </p>
      <p id="stats-kept">
        {rows?.some((row) => row.synced)
          ? 'Kept on your computers and, encrypted, on your sync servers. Only you can read them.'
          : single && !single.recording && !single.empty
            ? 'Recording is off. Earlier stats stay on this computer until you delete them.'
            : 'Your stats stay on this computer. Servers and other members can’t see them.'}
      </p>
      {single && (
        <div className="stats-row stats-delete">
          <div>
            <strong>Delete my stats</strong>
            <p role="status">
              {single.empty
                ? 'Nothing has been recorded yet.'
                : 'Deletes everything recorded so far.'}
            </p>
          </div>
          {remove(single)}
        </div>
      )}
      {deleting && (
        <DeleteStatsDialog
          profileId={deleting.id}
          name={several ? deleting.name : undefined}
          recording={deleting.recording}
          synced={deleting.synced}
          close={(deleted) => {
            setDeleting(null)
            opener.current?.focus()
            if (deleted) void refresh()
          }}
        />
      )}
    </section>
  )
}
