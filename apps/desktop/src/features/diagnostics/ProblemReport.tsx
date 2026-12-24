import { useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react'
import { useTime } from '../display/time'
import { readHistory, saveProblemReport } from './api'
import type { History } from './model'
import {
  asFiles,
  captureProblem,
  noteLimit,
  ranges,
  reviewProblem,
  withHistory,
  type Capture,
  type Range,
  type ReportFile,
} from './reports'
import type { Session, SystemInfo } from './useDiagnostics'
import '../display/display.css'

type Props = { session: Session | null; info: SystemInfo; finish: () => void }

export function ProblemReport({ session, info, finish }: Props) {
  const time = useTime()
  // Never give the serializer access to the locally displayed names.
  // Incoming readings and a new session must not refresh this draft.
  const [{ frozen, location }] = useState(() => ({
    frozen: captureProblem(info, session?.samples ?? [], time),
    location:
      [session?.local.serverName, session?.local.room].filter(Boolean).join('   /   ') || 'Offline',
  }))
  // Without history, the report covers the readings of this window alone.
  const [history, setHistory] = useState<History | null>()
  useEffect(() => {
    let disposed = false
    void readHistory()
      .catch(() => null)
      .then((value) => {
        if (!disposed) setHistory(value)
      })
    return () => {
      disposed = true
    }
  }, [])
  const [range, setRange] = useState<Range>(ranges[3])
  const capture = useMemo(
    () => (history ? withHistory(frozen, history, range, time) : frozen),
    [frozen, history, range, time],
  )
  const [note, setNote] = useState('')
  const [include, setInclude] = useState(false)
  const [review, setReview] = useState<ReturnType<typeof reviewProblem> | null>(null)
  const field = useRef<HTMLTextAreaElement>(null)
  useLayoutEffect(() => {
    if (!review) field.current?.focus()
  }, [review, history])
  if (history === undefined)
    return (
      <p role="status" className="diagnostics-wait">
        Reading diagnostics…
      </p>
    )
  return (
    <main
      className="diagnostics problem-report"
      onKeyDown={(e) => {
        if (e.key !== 'Escape' || e.nativeEvent.isComposing || e.repeat) return
        if (review) setReview(null)
        else finish()
      }}
    >
      <header>
        <h1>Diagnostics</h1>
        <span>{location}</span>
        <span className="diagnostics-live">Snapshot at {capture.captured}</span>
      </header>
      {review ? (
        <Review
          capture={capture}
          review={review}
          hadNote={!!note.trim()}
          edit={() => setReview(null)}
          finish={finish}
        />
      ) : (
        <>
          <section className="problem-body problem-draft">
            <h2>Report a problem</h2>
            <p className="problem-lead" role="status">
              {capture.coverage}
            </p>
            <p>
              {capture.period
                ? 'Includes connection, voice and events. Screen sharing covers the last minute.'
                : capture.connected
                  ? 'Includes connection, voice and screen sharing measurements, plus recent diagnostic events.'
                  : 'This report has your app build, operating system and capture time.'}
            </p>
            <p>No chat messages, recordings, screenshots or server addresses.</p>
            {capture.period && (
              <div className="problem-range" role="radiogroup" aria-labelledby="problem-range">
                <span id="problem-range">How far back</span>
                {ranges.map((option) => (
                  <label key={option.name} className="display-choice">
                    <input
                      type="radio"
                      name="problem-range"
                      checked={range === option}
                      onChange={() => setRange(option)}
                    />
                    {option.name}
                  </label>
                ))}
              </div>
            )}
            <label htmlFor="problem-note">What happened?</label> <span>Optional</span>
            <div className="problem-input">
              <textarea
                id="problem-note"
                ref={field}
                value={note}
                maxLength={noteLimit}
                aria-describedby="problem-privacy"
                placeholder="What were you doing, and what went wrong?"
                spellCheck={false}
                autoComplete="off"
                autoCorrect="off"
                onChange={(e) => {
                  setNote(e.target.value.slice(0, noteLimit))
                  setInclude(false)
                }}
              />
              <span>
                {note.length} / {noteLimit.toLocaleString('en')}
              </span>
            </div>
            <label className="problem-choice">
              <input
                type="checkbox"
                checked={include}
                disabled={!note.trim()}
                onChange={(e) => setInclude(e.target.checked)}
              />
              Include my note when copying or saving
            </label>
            <p id="problem-privacy">
              Check your words for names or private details. The note stays separate from
              diagnostics.
            </p>
          </section>
          <footer>
            <p>Nothing is sent automatically.</p>
            <button onClick={finish}>Discard</button>
            <button
              className="primary"
              onClick={() => setReview(reviewProblem(capture, note, include))}
            >
              Review report
            </button>
          </footer>
        </>
      )}
    </main>
  )
}

const filenames: ReportFile[] = ['report.json', 'diagnostics.log', 'schema.json', 'notes.txt']
type ReviewProps = {
  capture: Capture
  review: ReturnType<typeof reviewProblem>
  hadNote: boolean
  edit: () => void
  finish: () => void
}
type Feedback = 'copied' | 'blocked' | 'saved' | 'failed'

function Review({ capture, review, hadNote, edit, finish }: ReviewProps) {
  const [files, setFiles] = useState(false)
  const [file, setFile] = useState<ReportFile | null>(null)
  const [status, setStatus] = useState<Feedback | null>(null)
  const [busy, setBusy] = useState(false)
  const copyText = useRef<HTMLDivElement>(null)
  const fileContent = useRef<HTMLPreElement>(null)
  const title = useRef<HTMLHeadingElement>(null)
  const copyButton = useRef<HTMLButtonElement>(null)
  const saveButton = useRef<HTMLButtonElement>(null)
  const previousFile = useRef<ReportFile | null>(null)
  const viewButtons = useRef<Partial<Record<ReportFile, HTMLButtonElement | null>>>({})
  const words = review.files['notes.txt']

  useLayoutEffect(() => {
    if (file) fileContent.current?.focus()
    else if (previousFile.current) viewButtons.current[previousFile.current]?.focus()
    else title.current?.focus()
    previousFile.current = file
  }, [file])

  useLayoutEffect(() => {
    // Disabled buttons lose keyboard focus while the bridge is busy.
    if (busy || !status) return
    if (status === 'blocked') copyText.current?.focus()
    else if (status === 'copied') copyButton.current?.focus()
    else saveButton.current?.focus()
  }, [status, busy])

  const descriptions = {
    'report.json': capture.connected
      ? 'Build, time and details from the last minute.'
      : 'Build and time. No connection samples.',
    'diagnostics.log': capture.hasEvents
      ? capture.period
        ? 'Events and readings from ' + capture.period + '.'
        : 'Redacted events from the same snapshot.'
      : 'Empty. No events available.',
    'schema.json': 'How to read the report. No personal data.',
    'notes.txt': words ? 'Your reviewed note only.' : 'Empty. Your words stay out of the ZIP.',
  }
  const captions = {
    'report.json': 'The diagnostic snapshot. Your note is always kept out of this file.',
    'diagnostics.log': capture.hasEvents
      ? capture.period
        ? 'Events and readings from ' + capture.period + '. No names, addresses or messages.'
        : 'Events from the snapshot. No chat messages or notes.'
      : 'No diagnostic events were available.',
    'schema.json': 'The definition of the report format. It contains no session data.',
    'notes.txt': words
      ? 'Your separate note, exactly as it will be saved.'
      : 'This file will be empty.',
  }
  const feedback = {
    copied: 'Copied. Paste the report wherever you want to share it.',
    saved: 'ZIP saved on this computer. No file was sent.',
    blocked:
      'Clipboard blocked. Select the text above and press ' +
      (/Mac/i.test(navigator.platform) ? 'Command' : 'Ctrl') +
      '+C.',
    failed: 'Couldn’t save the ZIP. Try another folder. Your report hasn’t changed.',
  }
  const failed = status === 'blocked' || status === 'failed'
  async function copy() {
    setBusy(true)
    setFiles(false)
    setStatus(null)
    try {
      await navigator.clipboard.writeText(review.text)
      setStatus('copied')
    } catch {
      setStatus('blocked')
    } finally {
      setBusy(false)
    }
  }
  async function save() {
    setBusy(true)
    try {
      const saved = await saveProblemReport(asFiles(review.files))
      if (saved) {
        setFiles(true)
        setStatus('saved')
      }
    } catch {
      setFiles(true)
      setStatus('failed')
    } finally {
      setBusy(false)
    }
  }
  function fileShortcut(e: KeyboardEvent) {
    if (e.key !== 'Escape') return
    e.stopPropagation()
    if (!e.repeat) setFile(null)
  }

  if (file)
    return (
      <>
        <section className="problem-body problem-file" onKeyDown={fileShortcut}>
          <h2>{file}</h2>
          <p className="problem-lead">{captions[file]}</p>
          <pre ref={fileContent} tabIndex={0} aria-label={file + ' preview'}>
            {review.files[file] || <span>Empty file</span>}
          </pre>
        </section>
        <footer>
          <button onClick={() => setFile(null)} onKeyDown={fileShortcut}>
            Back to files
          </button>
        </footer>
      </>
    )
  return (
    <>
      <section className="problem-body problem-review">
        <h2 tabIndex={-1} ref={title}>
          Review your report
        </h2>
        <p className="problem-inclusion">
          <strong className={words ? 'included' : ''}>
            {words
              ? 'Your note is included.'
              : hadNote
                ? 'Your note is left out.'
                : 'No note included.'}
          </strong>
          Nothing is sent. You decide who gets a copy.
        </p>
        <nav aria-label="Report previews">
          <button
            aria-current={!files ? 'page' : undefined}
            onClick={() => {
              setFiles(false)
              setStatus(null)
            }}
          >
            Text to copy
          </button>
          <button
            aria-current={files ? 'page' : undefined}
            onClick={() => {
              setFiles(true)
              setStatus(null)
            }}
          >
            ZIP contents
          </button>
        </nav>
        {files ? (
          <div
            className="problem-box problem-files"
            role="region"
            tabIndex={0}
            aria-label="Files in this ZIP"
          >
            {filenames.map((name) => (
              <div key={name}>
                <strong>{name}</strong>
                <p>{descriptions[name]}</p>
                <button
                  ref={(el) => {
                    viewButtons.current[name] = el
                  }}
                  onClick={() => setFile(name)}
                  aria-label={'View ' + name}
                >
                  View
                </button>
              </div>
            ))}
            {words && <p className="problem-words">{words}</p>}
          </div>
        ) : (
          <div
            className="problem-box problem-text"
            aria-label="Text to copy"
            role="region"
            tabIndex={0}
            ref={copyText}
            onKeyDown={(e) => {
              if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') {
                e.preventDefault()
                window.getSelection()?.selectAllChildren(e.currentTarget)
              }
            }}
          >
            <strong>{capture.title}</strong>
            {'\n'}
            <span>{capture.details}</span>
            {'\n'}
            {capture.summary}
            {words && (
              <>
                {'\n'}
                <span className="included">My note</span>
                {'\n'}
                {words}
              </>
            )}
          </div>
        )}
        <p
          className={'problem-feedback' + (status && !failed ? ' success' : '')}
          role={failed ? 'alert' : 'status'}
        >
          {status
            ? feedback[status]
            : files
              ? 'Save ZIP opens a file chooser on this computer.'
              : 'Copy text copies only what’s above. The ZIP also includes diagnostic files.'}
        </p>
      </section>
      <footer className="problem-actions">
        <button disabled={busy} onClick={edit}>
          Edit
        </button>
        <button disabled={busy} onClick={finish}>
          {status === 'copied' || status === 'saved' ? 'Done' : 'Discard'}
        </button>
        <button ref={copyButton} disabled={busy} onClick={() => void copy()}>
          Copy text
        </button>
        <button ref={saveButton} disabled={busy} className="primary" onClick={() => void save()}>
          Save ZIP
        </button>
      </footer>
    </>
  )
}
