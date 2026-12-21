import { useEffect, useRef, useState } from 'react'
import { buildIdentity, type BuildIdentity } from '../testing/api'
import { errorText } from '../chat/api'
import { changeChannel, checkForUpdate, updateAvailable, loadChannel, useUpdates } from './store'
import { closeSettings, requestSettingsLeave } from '../settings/navigation'
import { useVoiceStore } from '../voice/store'
import { releaseHistory } from './releaseHistory'
import './updates.css'

const channels = [
  { value: 'testing', label: 'Stable', description: 'Standard releases' },
  { value: 'alpha', label: 'Alpha', description: 'Early builds with the newest changes' },
] as const
const buildChannels: Record<string, string> = {
  test: 'Testing',
  stable: 'Stable',
  alpha: 'Alpha',
  development: 'Development',
}

function platformName(target: string) {
  const [architecture] = target.split('-')
  if (target.endsWith('-apple-darwin')) return `macOS · ${architecture}`
  if (target.includes('-windows-')) return `Windows · ${architecture}`
  if (target.includes('-linux-')) return `Linux · ${architecture}`
  return target
}

function UpdateOffer() {
  const { status, busy, error } = useUpdates()
  const message = useRef<HTMLDivElement>(null)
  const active = useVoiceStore((s) => s.active)
  const room = useVoiceStore((s) =>
    active
      ? s.views[active.serverId]?.channels.find((c) => c.id === active.channelId)?.name
      : undefined,
  )
  if (!status?.version) return null
  const download = !!active && !status.ready
  let title = `Sideband ${status.version} is ${status.ready ? 'ready' : 'available'}.`
  let detail = 'Save your work before restarting Sideband.'
  let action = 'Install and restart'
  if (busy === 'download') {
    title = 'Downloading and verifying the update…'
    detail = active
      ? 'You can close Settings and keep talking.'
      : 'You can close Settings while the download finishes.'
  } else if (busy === 'install') {
    title = 'Installing and restarting…'
    detail = active
      ? 'Sideband is leaving voice and stopping any screen share.'
      : 'Sideband will reopen after the update.'
  } else if (download) {
    action = error ? 'Try again' : 'Download update'
    detail = error
      ? 'You’re still in voice. Download the update again to retry.'
      : 'Stay in voice while the update downloads. You choose when to restart.'
  } else if (active) {
    action = 'Leave voice and restart'
    detail = `Restarting leaves ${room ?? 'voice'} and ends any screen share. You can rejoin muted after the update.`
  } else if (error && status.ready) {
    action = 'Retry installation'
    detail = 'Try again or close Settings to return to the server.'
  }
  if (error)
    title = status.ready
      ? 'Couldn’t install the update.'
      : 'Couldn’t download or verify the update.'
  function proceed() {
    const run = () =>
      void updateAvailable(active && { serverId: active.serverId, channelId: active.channelId })
    if (download) {
      // The button disappears during transfer. Keep keyboard focus here,
      // without focusing the later action that will end the call.
      message.current?.focus({ preventScroll: true })
      run()
    } else requestSettingsLeave(run, 'window')
  }
  return (
    <section className="update-offer" aria-label="App update">
      <div tabIndex={-1} ref={message} role={error ? 'alert' : 'status'}>
        <h3>{title}</h3>
        <p>{detail}</p>
        {error && <p>{error}</p>}
      </div>
      {!busy && (
        <div className="update-actions">
          <button className="button primary" onClick={proceed}>
            {action}
          </button>
          {active && status.ready && (
            <button className="button secondary" onClick={closeSettings}>
              Later
            </button>
          )}
        </div>
      )}
      {status.notes && (
        <details>
          <summary>Release notes</summary>
          <pre>{status.notes}</pre>
        </details>
      )}
    </section>
  )
}

function ReleaseHistory({ installed }: { installed?: string }) {
  return (
    <details className="release-history">
      <summary>Release history</summary>
      {releaseHistory.map(({ version, title, date, sections }) => (
        <details key={version}>
          <summary>
            <span className="release-version">{version}</span>
            {version === installed && <span className="release-installed">Installed</span>}
            <span className="release-date">{date}</span>
            <span className="release-title">{title}</span>
          </summary>
          <div className="release-changes">
            {sections.map(({ heading, changes }) => (
              <section key={heading}>
                <h4>{heading}</h4>
                <ul>
                  {changes.map((change) => (
                    <li key={change}>{change}</li>
                  ))}
                </ul>
              </section>
            ))}
          </div>
        </details>
      ))}
    </details>
  )
}

export function UpdatesPanel() {
  const { channel, status, busy, error } = useUpdates()
  const [build, setBuild] = useState<BuildIdentity | null>(null)
  const [loadError, setLoadError] = useState('')
  const [copyResult, setCopyResult] = useState<{
    report: string
    status: 'copied' | 'manual'
  } | null>(null)
  const manualReport = useRef<HTMLTextAreaElement>(null)
  useEffect(() => {
    let live = true
    const failed = (e: unknown) => {
      if (live) setLoadError(errorText(e))
    }
    void loadChannel().catch(failed)
    void buildIdentity().then((value) => {
      if (live) setBuild(value)
    }, failed)
    return () => {
      live = false
    }
  }, [])
  const details = build
    ? [
        { label: 'Version', value: build.version },
        { label: 'Platform', value: build.target, display: platformName(build.target) },
        {
          label: 'Build channel',
          value: buildChannels[build.channel] ?? build.channel,
        },
        {
          label: 'Revision',
          value: build.commit + (build.dirty ? ' (modified)' : ''),
          display: build.commit.slice(0, 7) + (build.dirty ? ' (modified)' : ''),
        },
        {
          label: 'Origin',
          value: build.origin,
          display: build.origin === 'github-actions' ? 'GitHub Actions' : build.origin,
        },
      ]
    : []
  const preference = channels.find((option) => option.value === channel)
  const report =
    build && preference
      ? [
          ...details.map(({ label, value }) => `${label}: ${value}`),
          `Build profile: ${build.profile}`,
          `Update channel: ${preference.label}`,
        ].join('\n')
      : ''
  const copyStatus = copyResult?.report === report ? copyResult.status : null
  async function copyBuild() {
    try {
      await navigator.clipboard.writeText(report)
      setCopyResult({ report, status: 'copied' })
    } catch {
      setCopyResult({ report, status: 'manual' })
      manualReport.current?.focus()
    }
  }
  return (
    <section className="settings-page update-dialog">
      <UpdateOffer />
      <ReleaseHistory installed={build?.version} />
      <fieldset
        className="update-channels"
        disabled={!channel || busy === 'install' || busy === 'download'}
        aria-disabled={busy === 'switch' || undefined}
      >
        <legend>Update channel</legend>
        <p>Choose which releases this device checks for.</p>
        {channels.map((option) => (
          <label key={option.value}>
            <input
              type="radio"
              name="update-channel"
              aria-label={option.label}
              aria-describedby={`update-channel-${option.value}`}
              checked={channel === option.value}
              onChange={async () => {
                if (await changeChannel(option.value)) {
                  setCopyResult(null)
                }
              }}
            />
            <span>{option.label}</span>
            <small id={`update-channel-${option.value}`}>{option.description}</small>
          </label>
        ))}
      </fieldset>
      <h3>Build information</h3>
      {build && (
        <dl className="build-details">
          {details.map(({ label, value, display }) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd title={display ? value : undefined}>{display ?? value}</dd>
            </div>
          ))}
        </dl>
      )}
      <div className="settings-actions">
        {build && (
          <button
            className="button secondary"
            disabled={!report || busy === 'switch'}
            onClick={() => void copyBuild()}
          >
            Copy build info
          </button>
        )}
        <button
          className="button secondary"
          disabled={!!busy}
          onClick={() => void checkForUpdate(true)}
        >
          Check for updates
        </button>
      </div>
      {loadError && <p role="alert">{loadError}</p>}
      {copyStatus === 'copied' && (
        <p className="build-copied" role="status">
          Build info copied.
        </p>
      )}
      {copyStatus === 'manual' && (
        <section className="build-fallback" aria-labelledby="clipboard-unavailable">
          <h3 id="clipboard-unavailable">Clipboard unavailable</h3>
          <p id="build-copy-help">Select the report below and copy it manually.</p>
          <textarea
            aria-label="Full build report"
            aria-describedby="build-copy-help"
            ref={manualReport}
            readOnly
            autoFocus
            onFocus={(event) => event.currentTarget.select()}
            rows={7}
            value={report}
          />
        </section>
      )}
      {status?.enabled === false ? (
        <p role="status">
          This build uses manual updates. Download and install a newer installer. On Linux,
          automatic updates require the AppImage package.
        </p>
      ) : (
        status && !status.version && <p role="status">You’re up to date.</p>
      )}
      {(busy === 'check' || busy === 'switch') && <p role="status">Checking for updates…</p>}
      {error && !status?.version && <p role="alert">{error}</p>}
    </section>
  )
}
