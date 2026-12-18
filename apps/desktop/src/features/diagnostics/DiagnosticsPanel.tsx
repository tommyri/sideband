import { useEffect, useRef, useState } from 'react'
import { errorText } from '../../lib/errors'
import { useTime } from '../display/time'
import { exportTestReport } from '../testing/api'
import { finishProblemReport, onProblemRequest, openedForReport } from './api'
import { ProblemReport } from './ProblemReport'
import { asFiles, archive, freeze } from './reports'
import { useDiagnostics, type Session, type SystemInfo } from './useDiagnostics'
import { Connection, Overview, Sharing, Storage, Voice, Group } from './Sections'
import './diagnostics.css'
import './problem-report.css'

const sections = ['Overview', 'Connection', 'Voice', 'Screen sharing', 'Storage', 'Logs'] as const
type Section = (typeof sections)[number]

export function DiagnosticsPanel() {
  const { session, info } = useDiagnostics()
  const [origin, setOrigin] = useState<'help' | 'diagnostics' | null>(() =>
    openedForReport() ? 'help' : null,
  )
  const opener = useRef<HTMLButtonElement>(null)
  useEffect(() => onProblemRequest(() => setOrigin((current) => current ?? 'help')), [])
  function finish() {
    setOrigin(null)
    if (origin === 'help') void finishProblemReport().catch(() => opener.current?.focus())
    else requestAnimationFrame(() => opener.current?.focus())
  }
  if (session === undefined)
    return (
      <p role="status" className="diagnostics-wait">
        Reading diagnostics…
      </p>
    )
  // The live view follows connection changes. A report has a different
  // lifetime and stays mounted even if the next read fails.
  return (
    <>
      <div hidden={!!origin} className="diagnostics-workspace">
        {session ? (
          <Workspace
            key={session.local.sessionKey}
            {...session}
            info={info}
            reportButton={opener}
            start={() => setOrigin('diagnostics')}
          />
        ) : (
          <p role="status" className="diagnostics-wait">
            Diagnostics unavailable. Retrying…
          </p>
        )}
      </div>
      {origin && <ProblemReport session={session} info={info} finish={finish} />}
    </>
  )
}

function Workspace({
  local,
  samples,
  info,
  start,
  reportButton,
}: Session & {
  info: SystemInfo
  start: () => void
  reportButton: React.Ref<HTMLButtonElement>
}) {
  const [section, setSection] = useState<Section>('Overview')
  const [preview, setPreview] = useState<ReturnType<typeof archive> | null>(null)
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
    try {
      await exportTestReport(asFiles(preview), false, false)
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
              {preview['report.json']}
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
            <button
              onClick={() => void copy(preview['report.json'], 'Redacted diagnostics copied.')}
            >
              Copy diagnostics
            </button>
            <button className="primary" disabled={saving} onClick={() => void save()}>
              Save log bundle
            </button>
          </>
        ) : (
          <>
            <p>Reports stay on this computer until you share them.</p>
            <button ref={reportButton} onClick={start}>
              Report a problem
            </button>
            <button
              className="primary"
              ref={previewButton}
              onClick={() => {
                setStatus('')
                setPreview(archive(freeze(info, samples)))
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
