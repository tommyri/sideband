import { useEffect, useRef, useState } from 'react'
import { errorText } from '../../lib/errors'
import { useTime } from '../display/time'
import { exportTestReport } from '../testing/api'
import { missing } from '../testing/report'
import schema from '../testing/report.schema.json'
import { report, type LocalInfo, type Sample } from './model'
import { useDiagnostics, type SystemInfo } from './useDiagnostics'
import { Connection, Overview, Sharing, Storage, Voice, Group } from './Sections'
import './diagnostics.css'

const sections = ['Overview', 'Connection', 'Voice', 'Screen sharing', 'Storage', 'Logs'] as const
type Section = (typeof sections)[number]

export function DiagnosticsPanel() {
  const { session, info } = useDiagnostics()
  if (!session)
    return (
      <p role="status" className="diagnostics-wait">
        {session === null ? 'Diagnostics unavailable. Retrying…' : 'Reading diagnostics…'}
      </p>
    )
  return <Workspace key={session.local.sessionKey} {...session} info={info} />
}

// LocalInfo is never passed to the report builder. Keep the capture frozen
// across live updates, and discard it when the connection changes.
function freeze(info: SystemInfo, samples: Sample[]) {
  const { build, input, audio } = info
  const prefs = audio?.preferences
  const bundle = report(
    build ?? missing('Build information unavailable'),
    {
      shortcuts: input
        ? {
            running: input.running,
            suspended: input.suspended,
            systemBinding: input.systemBinding,
            backend: input.backend ?? null,
          }
        : missing('Input unavailable'),
      audio: prefs
        ? {
            mode: prefs.mode,
            threshold: prefs.threshold,
            gain: prefs.gain,
            noise: prefs.noise,
            echo: prefs.echo,
            jitterMin: prefs.jitterMin,
            jitterMax: prefs.jitterMax,
          }
        : missing('Audio settings unavailable'),
    },
    samples,
  )
  return {
    text: JSON.stringify(bundle, null, 2),
    log: JSON.stringify(samples.at(-1)?.snapshot.events ?? []),
  }
}

function Workspace({
  local,
  samples,
  info,
}: {
  local: LocalInfo
  samples: Sample[]
  info: SystemInfo
}) {
  const [section, setSection] = useState<Section>('Overview')
  const [preview, setPreview] = useState<ReturnType<typeof freeze> | null>(null)
  const [status, setStatus] = useState('')
  const [saving, setSaving] = useState(false)
  const back = useRef<HTMLButtonElement>(null)
  const previewButton = useRef<HTMLButtonElement>(null)
  const clock = useTime().clockSeconds
  const { snapshot: current } = samples[samples.length - 1]!
  const online = current.connection?.status === 'Connected'
  useEffect(() => {
    if (preview) back.current?.focus()
  }, [preview])
  function resume() {
    setPreview(null)
    setStatus('')
    requestAnimationFrame(() => previewButton.current?.focus())
  }
  async function copy(text: string, message: string) {
    try {
      await navigator.clipboard.writeText(text)
      setStatus(message)
    } catch {
      setStatus('Clipboard unavailable. Select the text to copy it manually.')
    }
  }
  async function save() {
    if (!preview || saving) return
    setSaving(true)
    const bytes = (s: string) => Array.from(new TextEncoder().encode(s))
    try {
      await exportTestReport(
        [
          { name: 'report.json', bytes: bytes(preview.text) },
          { name: 'schema.json', bytes: bytes(JSON.stringify(schema, null, 2)) },
          { name: 'diagnostics.log', bytes: bytes(preview.log) },
          { name: 'notes.txt', bytes: [] },
        ],
        false,
        false,
      )
      setStatus('Saved to Downloads.')
    } catch (e) {
      setStatus('Could not save the bundle. ' + errorText(e, 'Check that Downloads is writable.'))
    } finally {
      setSaving(false)
    }
  }
  const logs = current.events.map((e) => [clock.format(e.atMs), e.message] as const)
  return (
    <main
      className="diagnostics"
      onKeyDown={(e) => {
        if (preview && e.key === 'Escape') resume()
      }}
    >
      <header>
        <h1>Diagnostics</h1>
        <span>
          {[local.serverName, local.room].filter(Boolean).join('   /   ') ||
            current.connection?.status ||
            'Offline'}
        </span>
        {online && <span className="diagnostics-live">● &nbsp; Live · 1 s</span>}
      </header>
      <nav aria-label="Diagnostic sections">
        {preview ? (
          <button ref={back} onClick={resume}>
            ‹ &nbsp; Back
          </button>
        ) : (
          sections.map((name) => (
            <button
              key={name}
              aria-current={section === name ? 'page' : undefined}
              onClick={() => {
                setSection(name)
                setStatus('')
              }}
            >
              {name}
            </button>
          ))
        )}
      </nav>
      <div className="diagnostics-body" key={preview ? 'preview' : section}>
        <h2>{preview ? 'Support report' : section}</h2>
        {preview ? (
          <>
            <p>
              Review this snapshot before sharing. Live measurements continue in the background.
            </p>
            <pre tabIndex={0} aria-label="Diagnostics export preview">
              {preview.text}
            </pre>
          </>
        ) : (
          <>
            {section === 'Overview' && <Overview samples={samples} build={info.build} />}
            {section === 'Connection' && <Connection current={current} local={local} />}
            {section === 'Voice' && <Voice current={current} info={info} />}
            {section === 'Screen sharing' && <Sharing current={current} />}
            {section === 'Storage' && <Storage current={current} local={local} />}
            {section === 'Logs' && (
              <>
                <Group
                  title="Recent events"
                  rows={logs}
                  action={
                    <button
                      disabled={!logs.length}
                      onClick={() =>
                        void copy(logs.map((line) => line.join('  ')).join('\n'), 'Logs copied.')
                      }
                    >
                      Copy logs
                    </button>
                  }
                />
                <p role="status">
                  {status || 'Only diagnostic events are recorded. No message text or recordings.'}
                </p>
              </>
            )}
          </>
        )}
      </div>
      <footer>
        {preview ? (
          <>
            <p role="status">{status || 'Local preview only'}</p>
            <button onClick={() => void copy(preview.text, 'Redacted diagnostics copied.')}>
              Copy diagnostics
            </button>
            <button className="primary" disabled={saving} onClick={() => void save()}>
              Save log bundle
            </button>
          </>
        ) : (
          <>
            <p>Reports omit server names, paths and device identities.</p>
            <button
              className="primary"
              ref={previewButton}
              onClick={() => {
                setStatus('')
                setPreview(freeze(info, samples))
              }}
            >
              Preview report
            </button>
          </>
        )}
      </footer>
    </main>
  )
}
