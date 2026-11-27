import { useEffect, useRef, useState } from 'react'
import { getUpdateChannel, type Channel } from './api'
import { buildIdentity, type BuildIdentity } from '../testing/api'
import { errorText } from '../chat/api'
import { changeChannel, checkForUpdate, installAvailable, useUpdates } from './store'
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

export function UpdatesPanel() {
  const { status, busy, error } = useUpdates()
  const [channel, setChannel] = useState<Channel | null>(null)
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
    void getUpdateChannel().then((value) => {
      if (live) setChannel(value)
    }, failed)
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
      <fieldset className="update-channels" disabled={!channel || !!busy}>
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
                  setChannel(option.value)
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
          onClick={() => void checkForUpdate()}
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
        <p>
          This build uses manual updates. Download and install a newer installer. On Linux,
          automatic updates require the AppImage package.
        </p>
      ) : (
        status && (
          <p>
            {status.version ? `Sideband ${status.version} is available.` : 'You’re up to date.'}
          </p>
        )
      )}
      {status?.notes && <pre>{status.notes}</pre>}
      {busy && (
        <p role="status">
          {busy === 'install' ? 'Downloading, verifying and installing…' : 'Checking for updates…'}
        </p>
      )}
      {error && <p role="alert">{error}</p>}
      {status?.version && (
        <>
          <button
            className="button primary"
            disabled={!!busy}
            onClick={() => void installAvailable()}
          >
            Install and restart
          </button>
          <p>Leave voice and save your work before restarting.</p>
        </>
      )}
    </section>
  )
}
